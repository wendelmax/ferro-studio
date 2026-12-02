//! Ligação das bibliotecas de um programa em um único `Program`.
//!
//! Cada arquivo recebe um mapa `FunctionId` antigo → novo: a bytecode usa o
//! índice da definição ordenada por id, então precisamos de ids contíguos e
//! sem colisões. `BindingId` permanece local à função, como a bytecode espera.
//! As chamadas qualificadas (`Regras.calcular`) são resolvidas pelo par
//! `(chave, nome)` e trocadas por `Call`, que a bytecode compila por índice
//! numérico.

use std::collections::{HashMap, HashSet};

use crate::{
    BuiltinEnum, Diagnostic, Expr, ExprKind, FunctionId, Program, Span, Stmt, StmtKind, StringPart,
    Type, TypeId,
};

type Symbols = HashMap<(String, String), FunctionId>;
type FunctionMap = HashMap<FunctionId, FunctionId>;

/// Liga um programa principal às suas bibliotecas, em ordem de dependência.
/// Diversas entradas com a mesma chave representam arquivos de um mesmo
/// projeto; símbolos repetidos dentro da chave são erro.
pub fn link(libraries: &[(String, Program)], main: Program) -> Result<Program, Vec<Diagnostic>> {
    let mut errors = Vec::new();
    let mut groups: Vec<(String, Vec<Program>)> = Vec::new();
    for (key, program) in libraries {
        if !program.body.is_empty() || !program.bindings.is_empty() {
            let span = program.body.first().map_or(program.span, |stmt| stmt.span);
            errors.push(
                Diagnostic::error(
                    "ferro.link-library-entry",
                    format!(
                        "A biblioteca `{key}` não pode ter `funcao inicio()` nem variáveis globais"
                    ),
                    span,
                )
                .with_help("As bibliotecas expõem apenas funções auxiliares."),
            );
        }
        let contract_span = program
            .contracts
            .first()
            .map(|contract| contract.span)
            .or_else(|| {
                program
                    .contract_implementations
                    .first()
                    .map(|implementation| implementation.span)
            })
            .or_else(|| {
                program
                    .functions
                    .iter()
                    .find(|function| !function.generic_parameters.is_empty())
                    .map(|function| function.span)
            });
        if let Some(span) = contract_span {
            errors.push(
                Diagnostic::error(
                    "ferro.link-library-contract-unsupported",
                    format!("Contratos e funções genéricas limitadas ainda não podem ser exportados pela biblioteca `{key}`"),
                    span,
                )
                .with_help("Use contratos e funções genéricas no arquivo principal do programa nesta versão."),
            );
        }
        match groups.iter_mut().find(|(group_key, _)| group_key == key) {
            Some((_, files)) => files.push(program.clone()),
            None => groups.push((key.clone(), vec![program.clone()])),
        }
    }

    let mut rebased: Vec<(String, Program, FunctionMap)> = Vec::new();
    let mut symbols: Symbols = HashMap::new();
    let mut type_offset = 0u32;
    let mut next_function = 0u32;
    for (key, files) in groups {
        let mut seen_functions = HashSet::new();
        let mut seen_types = HashSet::new();
        for mut program in files {
            // Cópias importadas (`Regras.Famosa`) não são declarações do projeto.
            for definition in program
                .record_types
                .iter()
                .filter(|d| !d.name.contains('.'))
            {
                check_duplicate(
                    &mut seen_types,
                    &definition.name,
                    definition.span,
                    &key,
                    &mut errors,
                );
            }
            // `Resultado` e `Opcao` são gerados pelo compilador a cada uso, com
            // o mesmo nome: não são símbolos do usuário.
            for definition in program
                .enum_types
                .iter()
                .filter(|d| d.builtin.is_none() && !d.name.contains('.'))
            {
                check_duplicate(
                    &mut seen_types,
                    &definition.name,
                    definition.span,
                    &key,
                    &mut errors,
                );
            }
            for function in &program.functions {
                check_duplicate(
                    &mut seen_functions,
                    &function.source_name,
                    function.span,
                    &key,
                    &mut errors,
                );
            }
            rebase_types(&mut program, &|id| TypeId(id.0 + type_offset));
            let mut ids = FunctionMap::new();
            for function in &mut program.functions {
                let new_id = FunctionId(next_function);
                ids.insert(function.id, new_id);
                function.id = new_id;
                symbols.insert((key.clone(), function.source_name.clone()), new_id);
                next_function += 1;
            }
            type_offset += (program.record_types.len() + program.enum_types.len()) as u32;
            rebased.push((key.clone(), program, ids));
        }
    }

    let mut main = main;
    rebase_types(&mut main, &|id| TypeId(id.0 + type_offset));
    let mut main_ids = FunctionMap::new();
    for function in &mut main.functions {
        let new_id = FunctionId(next_function);
        main_ids.insert(function.id, new_id);
        function.id = new_id;
        next_function += 1;
    }
    // Registros e enums importados (`Regras.Famosa`) viram a definição da
    // biblioteca dona: um só tipo para quem cria o valor e quem o recebe.
    let mut owners: HashMap<String, TypeId> = HashMap::new();
    for (key, program, _) in &rebased {
        for (name, id) in program.record_types.iter().map(|d| (&d.name, d.id)).chain(
            program
                .enum_types
                .iter()
                .filter(|d| d.builtin.is_none())
                .map(|d| (&d.name, d.id)),
        ) {
            if !name.contains('.') {
                owners.insert(format!("{key}.{name}"), id);
            }
        }
    }
    for program in rebased
        .iter_mut()
        .map(|(_, program, _)| program)
        .chain(std::iter::once(&mut main))
    {
        unify_imported_types(program, &owners);
    }
    for (_, program, ids) in &mut rebased {
        rewrite_program(program, ids, &symbols, &mut errors);
    }
    rewrite_program(&mut main, &main_ids, &symbols, &mut errors);
    if !errors.is_empty() {
        return Err(errors);
    }

    let mut merged = Program {
        record_types: Vec::new(),
        enum_types: Vec::new(),
        contracts: main.contracts.clone(),
        contract_implementations: main.contract_implementations.clone(),
        bindings: main.bindings.clone(),
        body: main.body.clone(),
        functions: Vec::new(),
        span: main.span,
    };
    // Registros e enums de mesmo nome em projetos diferentes ganham o nome do
    // projeto (`Regras.Famosa`), como as funções: o Rust gerado não repete.
    let type_names: Vec<String> = rebased
        .iter()
        .flat_map(|(_, program, _)| {
            program.record_types.iter().map(|d| d.name.clone()).chain(
                program
                    .enum_types
                    .iter()
                    .filter(|d| d.builtin.is_none())
                    .map(|d| d.name.clone()),
            )
        })
        .chain(main.record_types.iter().map(|d| d.name.clone()))
        .chain(
            main.enum_types
                .iter()
                .filter(|d| d.builtin.is_none())
                .map(|d| d.name.clone()),
        )
        .collect();
    let repeated = |name: &str| {
        type_names
            .iter()
            .filter(|other| other.as_str() == name)
            .count()
            > 1
    };
    for (key, program, _) in &rebased {
        merged
            .record_types
            .extend(program.record_types.iter().cloned().map(|mut d| {
                if repeated(&d.name) {
                    d.name = format!("{key}.{}", d.name);
                }
                d
            }));
        merged
            .enum_types
            .extend(program.enum_types.iter().cloned().map(|mut d| {
                if d.builtin.is_none() && repeated(&d.name) {
                    d.name = format!("{key}.{}", d.name);
                }
                d
            }));
    }
    merged
        .record_types
        .extend(main.record_types.iter().cloned());
    merged.enum_types.extend(main.enum_types.iter().cloned());
    for (key, program, _) in &rebased {
        for function in &program.functions {
            let mut function = function.clone();
            if duplicate_name(&function.source_name, &rebased, &main) {
                function.source_name = format!("{key}.{}", function.source_name);
            }
            merged.functions.push(function);
        }
    }
    merged.functions.extend(main.functions.iter().cloned());
    Ok(merged)
}

/// Troca os tipos importados pela definição da biblioteca dona e tira as
/// cópias do programa.
fn unify_imported_types(program: &mut Program, owners: &HashMap<String, TypeId>) {
    let mut imported: HashMap<TypeId, TypeId> = HashMap::new();
    for (name, id) in program.record_types.iter().map(|d| (&d.name, d.id)).chain(
        program
            .enum_types
            .iter()
            .filter(|d| d.builtin.is_none())
            .map(|d| (&d.name, d.id)),
    ) {
        if let Some(&owner) = owners.get(name.as_str()) {
            imported.insert(id, owner);
        }
    }
    if imported.is_empty() {
        return;
    }
    let copies: HashSet<TypeId> = imported.keys().copied().collect();
    program.record_types.retain(|d| !copies.contains(&d.id));
    program.enum_types.retain(|d| !copies.contains(&d.id));
    rebase_types(program, &|id| imported.get(&id).copied().unwrap_or(id));
}

fn check_duplicate(
    seen: &mut HashSet<String>,
    name: &str,
    span: Span,
    key: &str,
    errors: &mut Vec<Diagnostic>,
) {
    if !seen.insert(name.to_owned()) {
        errors.push(
            Diagnostic::error(
                "ferro.link-duplicate-symbol",
                format!("O símbolo `{name}` já existe no projeto `{key}`"),
                span,
            )
            .with_help("Renomeie uma das declarações ou mova-a para outro projeto."),
        );
    }
}

fn duplicate_name(name: &str, rebased: &[(String, Program, FunctionMap)], main: &Program) -> bool {
    let count = rebased
        .iter()
        .flat_map(|(_, program, _)| program.functions.iter())
        .chain(main.functions.iter())
        .filter(|function| function.source_name == name)
        .count();
    count > 1
}

fn rebase_type(ty: &mut Type, map: &dyn Fn(TypeId) -> TypeId) {
    match ty {
        Type::Record(id) | Type::VectorRecord(id) | Type::Enum(id) | Type::VectorEnum(id) => {
            *id = map(*id);
        }
        _ => {}
    }
}

fn rebase_builtin(builtin: &mut BuiltinEnum, map: &dyn Fn(TypeId) -> TypeId) {
    match builtin {
        BuiltinEnum::Option(inner) => rebase_type(inner, map),
        BuiltinEnum::Result { ok, err } => {
            rebase_type(ok, map);
            rebase_type(err, map);
        }
    }
}

fn rebase_types(program: &mut Program, map: &dyn Fn(TypeId) -> TypeId) {
    for definition in &mut program.record_types {
        definition.id = map(definition.id);
        for field in &mut definition.fields {
            rebase_type(&mut field.ty, map);
        }
    }
    for definition in &mut program.enum_types {
        definition.id = map(definition.id);
        if let Some(builtin) = &mut definition.builtin {
            rebase_builtin(builtin, map);
        }
        for variant in &mut definition.variants {
            for payload in &mut variant.payload_types {
                rebase_type(payload, map);
            }
        }
    }
    for binding in &mut program.bindings {
        rebase_type(&mut binding.ty, map);
    }
    for function in &mut program.functions {
        if let Some(ty) = &mut function.return_type {
            rebase_type(ty, map);
        }
        for binding in &mut function.bindings {
            rebase_type(&mut binding.ty, map);
        }
        rewrite_types_in_expr(function.tail_expression.as_mut(), map);
        for stmt in &mut function.body {
            rewrite_types_in_stmt(stmt, map);
        }
    }
    for stmt in &mut program.body {
        rewrite_types_in_stmt(stmt, map);
    }
}

fn rewrite_types_in_expr(expr: Option<&mut Expr>, map: &dyn Fn(TypeId) -> TypeId) {
    let Some(expr) = expr else {
        return;
    };
    rebase_type(&mut expr.ty, map);
    match &mut expr.kind {
        ExprKind::Call { arguments, .. }
        | ExprKind::HostCall { arguments, .. }
        | ExprKind::LibraryCall { arguments, .. }
        | ExprKind::VectorLiteral(arguments) => {
            for argument in arguments {
                rewrite_types_in_expr(Some(argument), map);
            }
        }
        ExprKind::RecordLiteral { type_id, fields } => {
            *type_id = map(*type_id);
            for field in fields {
                rewrite_types_in_expr(Some(field), map);
            }
        }
        ExprKind::EnumConstructor {
            type_id, payload, ..
        } => {
            *type_id = map(*type_id);
            for item in payload {
                rewrite_types_in_expr(Some(item), map);
            }
        }
        ExprKind::ContractCall {
            receiver,
            arguments,
            ..
        } => {
            rewrite_types_in_expr(Some(receiver), map);
            for argument in arguments {
                rewrite_types_in_expr(Some(argument), map);
            }
        }
        ExprKind::Field { value, .. }
        | ExprKind::Try { operand: value }
        | ExprKind::Parenthesized(value) => rewrite_types_in_expr(Some(value), map),
        ExprKind::Index { index, .. } | ExprKind::VectorGet { index, .. } => {
            rewrite_types_in_expr(Some(index), map);
        }
        ExprKind::InterpolatedString { parts } => {
            for part in parts {
                if let StringPart::Expression(inner, _) = part {
                    rewrite_types_in_expr(Some(inner), map);
                }
            }
        }
        ExprKind::Unary { operand, .. } => rewrite_types_in_expr(Some(operand), map),
        ExprKind::Binary { left, right, .. } => {
            rewrite_types_in_expr(Some(left), map);
            rewrite_types_in_expr(Some(right), map);
        }
        ExprKind::Read { target } => {
            if let Some(ty) = target {
                rebase_type(ty, map);
            }
        }
        ExprKind::Binding(_)
        | ExprKind::Length { .. }
        | ExprKind::VectorPop { .. }
        | ExprKind::Integer(_)
        | ExprKind::Real(_)
        | ExprKind::Boolean(_)
        | ExprKind::String(_)
        | ExprKind::Resource(_)
        | ExprKind::Character(_) => {}
    }
}

fn rewrite_types_in_stmt(stmt: &mut Stmt, map: &dyn Fn(TypeId) -> TypeId) {
    match &mut stmt.kind {
        StmtKind::Expression(expression) => rewrite_types_in_expr(Some(expression), map),
        StmtKind::Declare { initializer, .. } | StmtKind::Return { value: initializer } => {
            rewrite_types_in_expr(initializer.as_mut(), map);
        }
        StmtKind::Assign { value, .. }
        | StmtKind::FieldAssign { value, .. }
        | StmtKind::IndexAssign { value, .. }
        | StmtKind::VectorPush { value, .. } => rewrite_types_in_expr(Some(value), map),
        StmtKind::Choose { value, arms } => {
            rewrite_types_in_expr(Some(value), map);
            for arm in arms {
                for stmt in &mut arm.body {
                    rewrite_types_in_stmt(stmt, map);
                }
            }
        }
        StmtKind::Call { arguments, .. }
        | StmtKind::HostCall { arguments, .. }
        | StmtKind::LibraryCall { arguments, .. } => {
            for argument in arguments {
                rewrite_types_in_expr(Some(argument), map);
            }
        }
        StmtKind::Write(values) => {
            for value in values {
                rewrite_types_in_expr(Some(value), map);
            }
        }
        StmtKind::If {
            condition,
            then_branch,
            else_branch,
        } => {
            rewrite_types_in_expr(Some(condition), map);
            for stmt in then_branch
                .iter_mut()
                .chain(else_branch.iter_mut().flatten())
            {
                rewrite_types_in_stmt(stmt, map);
            }
        }
        StmtKind::While { condition, body } | StmtKind::DoWhile { condition, body } => {
            rewrite_types_in_expr(Some(condition), map);
            for stmt in body {
                rewrite_types_in_stmt(stmt, map);
            }
        }
        StmtKind::For {
            initializer,
            condition,
            step,
            body,
        } => {
            rewrite_types_in_stmt(initializer, map);
            rewrite_types_in_expr(Some(condition), map);
            rewrite_types_in_stmt(step, map);
            for stmt in body {
                rewrite_types_in_stmt(stmt, map);
            }
        }
        StmtKind::Read { .. } | StmtKind::LoopControl { .. } | StmtKind::VectorPop { .. } => {}
    }
}

fn rewrite_program(
    program: &mut Program,
    ids: &FunctionMap,
    symbols: &Symbols,
    errors: &mut Vec<Diagnostic>,
) {
    for implementation in &mut program.contract_implementations {
        for function in &mut implementation.functions {
            if let Some(id) = ids.get(function) {
                *function = *id;
            }
        }
    }
    for stmt in &mut program.body {
        rewrite_stmt(stmt, ids, symbols, errors);
    }
    for function in &mut program.functions {
        for stmt in &mut function.body {
            rewrite_stmt(stmt, ids, symbols, errors);
        }
        rewrite_expr(function.tail_expression.as_mut(), ids, symbols, errors);
    }
}

fn rewrite_expr(
    expr: Option<&mut Expr>,
    ids: &FunctionMap,
    symbols: &Symbols,
    errors: &mut Vec<Diagnostic>,
) {
    let Some(expr) = expr else {
        return;
    };
    let span = expr.span;
    let mut library_call = None;
    match &mut expr.kind {
        ExprKind::Call {
            function,
            arguments,
        } => {
            if let Some(id) = ids.get(function) {
                *function = *id;
            }
            for argument in arguments {
                rewrite_expr(Some(argument), ids, symbols, errors);
            }
        }
        ExprKind::ContractCall {
            receiver,
            arguments,
            ..
        } => {
            rewrite_expr(Some(receiver), ids, symbols, errors);
            for argument in arguments {
                rewrite_expr(Some(argument), ids, symbols, errors);
            }
        }
        // `HostCall` é sempre um módulo embutido: namespaces de projeto usam
        // `LibraryCall` e só elas podem virar `Call` aqui.
        ExprKind::HostCall { arguments, .. } => {
            for argument in arguments {
                rewrite_expr(Some(argument), ids, symbols, errors);
            }
        }
        ExprKind::LibraryCall {
            project,
            name,
            arguments,
        } => {
            for argument in arguments {
                rewrite_expr(Some(argument), ids, symbols, errors);
            }
            library_call = symbols.get(&(project.clone(), name.clone())).copied();
            if library_call.is_none() {
                errors.push(missing_symbol(project, name, span));
            }
        }
        ExprKind::RecordLiteral { fields, .. } | ExprKind::VectorLiteral(fields) => {
            for field in fields {
                rewrite_expr(Some(field), ids, symbols, errors);
            }
        }
        ExprKind::EnumConstructor { payload, .. } => {
            for item in payload {
                rewrite_expr(Some(item), ids, symbols, errors);
            }
        }
        ExprKind::Field { value, .. }
        | ExprKind::Try { operand: value }
        | ExprKind::Parenthesized(value) => {
            rewrite_expr(Some(value), ids, symbols, errors);
        }
        ExprKind::Index { index, .. } | ExprKind::VectorGet { index, .. } => {
            rewrite_expr(Some(index), ids, symbols, errors);
        }
        ExprKind::InterpolatedString { parts } => {
            for part in parts {
                if let StringPart::Expression(inner, _) = part {
                    rewrite_expr(Some(inner), ids, symbols, errors);
                }
            }
        }
        ExprKind::Unary { operand, .. } => {
            rewrite_expr(Some(operand), ids, symbols, errors);
        }
        ExprKind::Binary { left, right, .. } => {
            rewrite_expr(Some(left), ids, symbols, errors);
            rewrite_expr(Some(right), ids, symbols, errors);
        }
        ExprKind::Binding(_)
        | ExprKind::Length { .. }
        | ExprKind::VectorPop { .. }
        | ExprKind::Integer(_)
        | ExprKind::Real(_)
        | ExprKind::Boolean(_)
        | ExprKind::String(_)
        | ExprKind::Resource(_)
        | ExprKind::Read { .. }
        | ExprKind::Character(_) => {}
    }
    let Some(function) = library_call else {
        return;
    };
    let ExprKind::LibraryCall { arguments, .. } =
        std::mem::replace(&mut expr.kind, ExprKind::Integer(0))
    else {
        unreachable!("LibraryCall inspecionado acima");
    };
    expr.kind = ExprKind::Call {
        function,
        arguments,
    };
}

fn rewrite_stmt(
    stmt: &mut Stmt,
    ids: &FunctionMap,
    symbols: &Symbols,
    errors: &mut Vec<Diagnostic>,
) {
    let span = stmt.span;
    let mut library_call = None;
    match &mut stmt.kind {
        StmtKind::Expression(expression) => rewrite_expr(Some(expression), ids, symbols, errors),
        StmtKind::Call {
            function,
            arguments,
        } => {
            if let Some(id) = ids.get(function) {
                *function = *id;
            }
            for argument in arguments {
                rewrite_expr(Some(argument), ids, symbols, errors);
            }
        }
        StmtKind::HostCall { arguments, .. } => {
            for argument in arguments {
                rewrite_expr(Some(argument), ids, symbols, errors);
            }
        }
        StmtKind::LibraryCall {
            project,
            name,
            arguments,
        } => {
            for argument in arguments {
                rewrite_expr(Some(argument), ids, symbols, errors);
            }
            library_call = symbols.get(&(project.clone(), name.clone())).copied();
            if library_call.is_none() {
                errors.push(missing_symbol(project, name, span));
            }
        }
        StmtKind::Declare { initializer, .. } => {
            rewrite_expr(initializer.as_mut(), ids, symbols, errors);
        }
        StmtKind::Assign { value, .. }
        | StmtKind::FieldAssign { value, .. }
        | StmtKind::IndexAssign { value, .. }
        | StmtKind::VectorPush { value, .. } => {
            rewrite_expr(Some(value), ids, symbols, errors);
        }
        StmtKind::Choose { value, arms } => {
            rewrite_expr(Some(value), ids, symbols, errors);
            for arm in arms {
                for stmt in &mut arm.body {
                    rewrite_stmt(stmt, ids, symbols, errors);
                }
            }
        }
        StmtKind::Write(values) => {
            for value in values {
                rewrite_expr(Some(value), ids, symbols, errors);
            }
        }
        StmtKind::Return { value } => {
            rewrite_expr(value.as_mut(), ids, symbols, errors);
        }
        StmtKind::If {
            condition,
            then_branch,
            else_branch,
        } => {
            rewrite_expr(Some(condition), ids, symbols, errors);
            for stmt in then_branch
                .iter_mut()
                .chain(else_branch.iter_mut().flatten())
            {
                rewrite_stmt(stmt, ids, symbols, errors);
            }
        }
        StmtKind::While { condition, body } | StmtKind::DoWhile { condition, body } => {
            rewrite_expr(Some(condition), ids, symbols, errors);
            for stmt in body {
                rewrite_stmt(stmt, ids, symbols, errors);
            }
        }
        StmtKind::For {
            initializer,
            condition,
            step,
            body,
        } => {
            rewrite_stmt(initializer, ids, symbols, errors);
            rewrite_expr(Some(condition), ids, symbols, errors);
            rewrite_stmt(step, ids, symbols, errors);
            for stmt in body {
                rewrite_stmt(stmt, ids, symbols, errors);
            }
        }
        StmtKind::Read { .. } | StmtKind::LoopControl { .. } | StmtKind::VectorPop { .. } => {}
    }
    let Some(function) = library_call else {
        return;
    };
    let StmtKind::LibraryCall { arguments, .. } = std::mem::replace(
        &mut stmt.kind,
        StmtKind::LoopControl {
            control: crate::LoopControl::Break,
        },
    ) else {
        unreachable!("LibraryCall inspecionado acima");
    };
    stmt.kind = StmtKind::Call {
        function,
        arguments,
    };
}

fn missing_symbol(project: &str, name: &str, span: Span) -> Diagnostic {
    Diagnostic::error(
        "ferro.link-missing-symbol",
        format!("A biblioteca `{project}` não oferece a função `{name}`"),
        span,
    )
    .with_help("Declare a função na biblioteca e acrescente a referência ao projeto.")
}

#[cfg(test)]
mod tests {
    use super::super::{
        Binding, BindingId, Expr, ExprKind, Function, FunctionId, Mutability, Program, RecordDef,
        RecordField, Span, Stmt, StmtKind, Type, TypeId,
    };
    use super::link;

    fn function(id: u32, name: &str) -> Function {
        Function {
            id: FunctionId(id),
            source_name: name.to_owned(),
            parameters: vec![],
            bindings: vec![],
            return_type: Some(Type::Integer),
            body: vec![],
            tail_expression: Some(Expr {
                kind: ExprKind::Integer(1),
                ty: Type::Integer,
                span: Span::default(),
            }),
            generic_parameters: vec![],
            span: Span::default(),
        }
    }

    fn function_with_tail(id: u32, name: &str, kind: ExprKind) -> Function {
        let mut definition = function(id, name);
        definition.tail_expression = Some(Expr {
            kind,
            ty: Type::Integer,
            span: Span::default(),
        });
        definition
    }

    fn calcular_program() -> Program {
        Program {
            record_types: vec![],
            enum_types: vec![],
            contracts: vec![],
            contract_implementations: vec![],
            bindings: vec![],
            body: vec![],
            functions: vec![function(0, "calcular")],
            span: Span::default(),
        }
    }

    fn main_program() -> Program {
        Program {
            record_types: vec![],
            enum_types: vec![],
            contracts: vec![],
            contract_implementations: vec![],
            bindings: vec![],
            body: vec![],
            functions: vec![],
            span: Span::default(),
        }
    }

    fn main_with_library_call(project: &str) -> Program {
        Program {
            body: vec![Stmt {
                kind: StmtKind::Write(vec![Expr {
                    kind: ExprKind::LibraryCall {
                        project: project.to_owned(),
                        name: "calcular".to_owned(),
                        arguments: vec![],
                    },
                    ty: Type::Integer,
                    span: Span::default(),
                }]),
                span: Span::default(),
            }],
            bindings: vec![Binding {
                id: BindingId(0),
                source_name: "x".to_owned(),
                ty: Type::Integer,
                mutability: Mutability::Immutable,
                is_const: true,
                span: Span::default(),
            }],
            ..main_program()
        }
    }

    #[test]
    fn rejects_duplicate_symbols_and_library_entry_points() {
        let errors = link(
            &[
                ("Regras".into(), calcular_program()),
                ("Regras".into(), calcular_program()),
            ],
            main_program(),
        )
        .unwrap_err();
        assert!(
            errors
                .iter()
                .any(|d| d.code == "ferro.link-duplicate-symbol")
        );

        let mut library = calcular_program();
        library.body = vec![Stmt {
            kind: StmtKind::Write(vec![]),
            span: Span::default(),
        }];
        let errors = link(&[("Regras".into(), library)], main_program()).unwrap_err();
        assert!(errors.iter().any(|d| d.code == "ferro.link-library-entry"));
    }

    #[test]
    fn rewrites_library_calls_and_reports_missing_symbols() {
        let linked = link(
            &[("Regras".into(), calcular_program())],
            main_with_library_call("Regras"),
        )
        .unwrap();
        let StmtKind::Write(values) = &linked.body[0].kind else {
            panic!("escrita ausente");
        };
        assert!(matches!(
            values[0].kind,
            ExprKind::Call {
                function: FunctionId(0),
                ..
            }
        ));

        let errors = link(
            &[("Regras".into(), calcular_program())],
            main_with_library_call("Outras"),
        )
        .unwrap_err();
        assert!(errors.iter().any(|d| d.code == "ferro.link-missing-symbol"));
    }

    #[test]
    fn mangles_equal_library_function_names_so_debug_frames_keep_their_file() {
        let linked = link(
            &[
                ("Regras".into(), calcular_program()),
                ("Extras".into(), calcular_program()),
            ],
            main_program(),
        )
        .unwrap();
        let names: Vec<_> = linked
            .functions
            .iter()
            .map(|f| f.source_name.as_str())
            .collect();
        assert_eq!(names, ["Regras.calcular", "Extras.calcular"]);
    }

    #[test]
    fn rebases_type_ids_of_libraries_and_main() {
        let mut library = calcular_program();
        library.record_types = vec![RecordDef {
            id: TypeId(0),
            name: "Ponto".to_owned(),
            fields: vec![RecordField {
                name: "x".to_owned(),
                ty: Type::Integer,
                span: Span::default(),
            }],
            span: Span::default(),
        }];
        library.functions[0].tail_expression = Some(Expr {
            kind: ExprKind::RecordLiteral {
                type_id: TypeId(0),
                fields: vec![Expr {
                    kind: ExprKind::Integer(1),
                    ty: Type::Integer,
                    span: Span::default(),
                }],
            },
            ty: Type::Record(TypeId(0)),
            span: Span::default(),
        });
        let mut main = main_program();
        main.record_types = vec![RecordDef {
            id: TypeId(0),
            name: "Local".to_owned(),
            fields: vec![],
            span: Span::default(),
        }];

        let linked = link(&[("Regras".into(), library)], main).unwrap();
        assert_eq!(
            linked
                .record_types
                .iter()
                .map(|definition| definition.id.0)
                .collect::<Vec<_>>(),
            [0, 1]
        );
        let tail = linked.functions[0].tail_expression.as_ref().unwrap();
        assert_eq!(tail.ty, Type::Record(TypeId(0)));
        assert!(matches!(
            tail.kind,
            ExprKind::RecordLiteral {
                type_id: TypeId(0),
                ..
            }
        ));
    }

    #[test]
    fn assigns_contiguous_ids_to_definitions_and_rewrites_calls() {
        let mut first = calcular_program();
        first.functions = vec![
            function_with_tail(
                0,
                "um",
                ExprKind::Call {
                    function: FunctionId(1),
                    arguments: vec![],
                },
            ),
            function_with_tail(1, "dois", ExprKind::Integer(2)),
        ];
        let mut second = calcular_program();
        second.functions = vec![function_with_tail(
            0,
            "chamar",
            ExprKind::LibraryCall {
                project: "Primeira".into(),
                name: "dois".into(),
                arguments: vec![],
            },
        )];
        let mut main = main_program();
        main.functions = vec![function(0, "aux")];
        main.body = vec![Stmt {
            kind: StmtKind::Call {
                function: FunctionId(0),
                arguments: vec![],
            },
            span: Span::default(),
        }];

        let linked = link(
            &[("Primeira".into(), first), ("Segunda".into(), second)],
            main,
        )
        .unwrap();
        let ids: Vec<_> = linked
            .functions
            .iter()
            .map(|definition| definition.id.0)
            .collect();
        assert_eq!(ids, [0, 1, 2, 3]);
        let StmtKind::Call { function, .. } = &linked.body[0].kind else {
            panic!("chama ausente");
        };
        assert_eq!(*function, FunctionId(3));
        assert!(matches!(
            &linked.functions[0].tail_expression.as_ref().unwrap().kind,
            ExprKind::Call {
                function: FunctionId(1),
                ..
            }
        ));
        assert!(matches!(
            &linked.functions[2].tail_expression.as_ref().unwrap().kind,
            ExprKind::Call {
                function: FunctionId(1),
                ..
            }
        ));
    }

    #[test]
    fn reports_missing_symbol_for_qualified_statement_and_keeps_native_host_calls() {
        let mut main = main_program();
        main.body = vec![Stmt {
            kind: StmtKind::LibraryCall {
                project: "Regras".into(),
                name: "avisar".into(),
                arguments: vec![],
            },
            span: Span::default(),
        }];
        let errors = link(&[], main).unwrap_err();
        assert!(errors.iter().any(|d| d.code == "ferro.link-missing-symbol"));

        let mut main = main_program();
        main.body = vec![Stmt {
            kind: StmtKind::HostCall {
                module: "Util".into(),
                name: "aguarde".into(),
                arguments: vec![],
            },
            span: Span::default(),
        }];
        assert!(link(&[], main).is_ok());
    }
}
