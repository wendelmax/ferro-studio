//! Ligação das bibliotecas de um programa em um único `Program`.
//!
//! Cada biblioteca tem seus `FunctionId` e `TypeId` deslocados antes de entrar
//! no programa final; `BindingId` permanece local à função, como a bytecode
//! espera. As chamadas qualificadas (`Regras.calcular`) são resolvidas pelo par
//! `(chave, nome)` e trocadas por `Call`, que a bytecode compila por índice
//! numérico.

use std::collections::{HashMap, HashSet};

use crate::{
    BuiltinEnum, Diagnostic, Expr, ExprKind, FunctionId, Program, Span, Stmt, StmtKind, StringPart,
    Type, TypeId,
};

type Symbols = HashMap<(String, String), FunctionId>;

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
                    format!("A biblioteca `{key}` não pode ter `funcao inicio()`"),
                    span,
                )
                .with_help("As bibliotecas expõem apenas funções auxiliares."),
            );
        }
        match groups.iter_mut().find(|(group_key, _)| group_key == key) {
            Some((_, files)) => files.push(program.clone()),
            None => groups.push((key.clone(), vec![program.clone()])),
        }
    }

    let mut rebased: Vec<(String, Program)> = Vec::new();
    let mut symbols: Symbols = HashMap::new();
    let mut type_offset = 0u32;
    let mut function_offset = 0u32;
    for (key, files) in groups {
        let mut seen_functions = HashSet::new();
        let mut seen_types = HashSet::new();
        for mut program in files {
            for definition in &program.record_types {
                check_duplicate(
                    &mut seen_types,
                    &definition.name,
                    definition.span,
                    &key,
                    &mut errors,
                );
            }
            for definition in &program.enum_types {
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
            rebase_types(&mut program, type_offset);
            for function in &mut program.functions {
                function.id = FunctionId(function.id.0 + function_offset);
                symbols.insert((key.clone(), function.source_name.clone()), function.id);
                function_offset += 1;
            }
            type_offset += (program.record_types.len() + program.enum_types.len()) as u32;
            rebased.push((key.clone(), program));
        }
    }

    let mut main = main;
    rebase_types(&mut main, type_offset);
    for (_, program) in &mut rebased {
        rewrite_program(program, 0, &symbols, &mut errors);
    }
    rewrite_program(&mut main, function_offset, &symbols, &mut errors);
    if !errors.is_empty() {
        return Err(errors);
    }

    let mut merged = Program {
        record_types: Vec::new(),
        enum_types: Vec::new(),
        bindings: main.bindings.clone(),
        body: main.body.clone(),
        functions: Vec::new(),
        span: main.span,
    };
    for (_, program) in &rebased {
        merged
            .record_types
            .extend(program.record_types.iter().cloned());
        merged.enum_types.extend(program.enum_types.iter().cloned());
    }
    merged
        .record_types
        .extend(main.record_types.iter().cloned());
    merged.enum_types.extend(main.enum_types.iter().cloned());
    for (key, program) in &rebased {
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

fn duplicate_name(name: &str, rebased: &[(String, Program)], main: &Program) -> bool {
    let count = rebased
        .iter()
        .flat_map(|(_, program)| program.functions.iter())
        .chain(main.functions.iter())
        .filter(|function| function.source_name == name)
        .count();
    count > 1
}

fn rebase_type(ty: &mut Type, offset: u32) {
    match ty {
        Type::Record(id) | Type::VectorRecord(id) | Type::Enum(id) | Type::VectorEnum(id) => {
            *id = TypeId(id.0 + offset);
        }
        _ => {}
    }
}

fn rebase_builtin(builtin: &mut BuiltinEnum, offset: u32) {
    match builtin {
        BuiltinEnum::Option(inner) => rebase_type(inner, offset),
        BuiltinEnum::Result { ok, err } => {
            rebase_type(ok, offset);
            rebase_type(err, offset);
        }
    }
}

fn rebase_types(program: &mut Program, offset: u32) {
    for definition in &mut program.record_types {
        definition.id = TypeId(definition.id.0 + offset);
        for field in &mut definition.fields {
            rebase_type(&mut field.ty, offset);
        }
    }
    for definition in &mut program.enum_types {
        definition.id = TypeId(definition.id.0 + offset);
        if let Some(builtin) = &mut definition.builtin {
            rebase_builtin(builtin, offset);
        }
        for variant in &mut definition.variants {
            for payload in &mut variant.payload_types {
                rebase_type(payload, offset);
            }
        }
    }
    for binding in &mut program.bindings {
        rebase_type(&mut binding.ty, offset);
    }
    for function in &mut program.functions {
        if let Some(ty) = &mut function.return_type {
            rebase_type(ty, offset);
        }
        for binding in &mut function.bindings {
            rebase_type(&mut binding.ty, offset);
        }
        rewrite_types_in_expr(function.tail_expression.as_mut(), offset);
        for stmt in &mut function.body {
            rewrite_types_in_stmt(stmt, offset);
        }
    }
    for stmt in &mut program.body {
        rewrite_types_in_stmt(stmt, offset);
    }
}

fn rewrite_types_in_expr(expr: Option<&mut Expr>, offset: u32) {
    let Some(expr) = expr else {
        return;
    };
    rebase_type(&mut expr.ty, offset);
    match &mut expr.kind {
        ExprKind::Call { arguments, .. }
        | ExprKind::HostCall { arguments, .. }
        | ExprKind::LibraryCall { arguments, .. }
        | ExprKind::VectorLiteral(arguments) => {
            for argument in arguments {
                rewrite_types_in_expr(Some(argument), offset);
            }
        }
        ExprKind::RecordLiteral { type_id, fields } => {
            *type_id = TypeId(type_id.0 + offset);
            for field in fields {
                rewrite_types_in_expr(Some(field), offset);
            }
        }
        ExprKind::EnumConstructor {
            type_id, payload, ..
        } => {
            *type_id = TypeId(type_id.0 + offset);
            for item in payload {
                rewrite_types_in_expr(Some(item), offset);
            }
        }
        ExprKind::Field { value, .. }
        | ExprKind::Try { operand: value }
        | ExprKind::Parenthesized(value) => rewrite_types_in_expr(Some(value), offset),
        ExprKind::Index { index, .. } | ExprKind::VectorGet { index, .. } => {
            rewrite_types_in_expr(Some(index), offset);
        }
        ExprKind::InterpolatedString { parts } => {
            for part in parts {
                if let StringPart::Expression(inner, _) = part {
                    rewrite_types_in_expr(Some(inner), offset);
                }
            }
        }
        ExprKind::Unary { operand, .. } => rewrite_types_in_expr(Some(operand), offset),
        ExprKind::Binary { left, right, .. } => {
            rewrite_types_in_expr(Some(left), offset);
            rewrite_types_in_expr(Some(right), offset);
        }
        ExprKind::Read { target } => {
            if let Some(ty) = target {
                rebase_type(ty, offset);
            }
        }
        ExprKind::Binding(_)
        | ExprKind::Length { .. }
        | ExprKind::VectorPop { .. }
        | ExprKind::Integer(_)
        | ExprKind::Real(_)
        | ExprKind::Boolean(_)
        | ExprKind::String(_)
        | ExprKind::Character(_) => {}
    }
}

fn rewrite_types_in_stmt(stmt: &mut Stmt, offset: u32) {
    match &mut stmt.kind {
        StmtKind::Declare { initializer, .. } | StmtKind::Return { value: initializer } => {
            rewrite_types_in_expr(initializer.as_mut(), offset);
        }
        StmtKind::Assign { value, .. }
        | StmtKind::FieldAssign { value, .. }
        | StmtKind::IndexAssign { value, .. }
        | StmtKind::VectorPush { value, .. } => rewrite_types_in_expr(Some(value), offset),
        StmtKind::Choose { value, arms } => {
            rewrite_types_in_expr(Some(value), offset);
            for arm in arms {
                for stmt in &mut arm.body {
                    rewrite_types_in_stmt(stmt, offset);
                }
            }
        }
        StmtKind::Call { arguments, .. } | StmtKind::HostCall { arguments, .. } => {
            for argument in arguments {
                rewrite_types_in_expr(Some(argument), offset);
            }
        }
        StmtKind::Write(values) => {
            for value in values {
                rewrite_types_in_expr(Some(value), offset);
            }
        }
        StmtKind::If {
            condition,
            then_branch,
            else_branch,
        } => {
            rewrite_types_in_expr(Some(condition), offset);
            for stmt in then_branch
                .iter_mut()
                .chain(else_branch.iter_mut().flatten())
            {
                rewrite_types_in_stmt(stmt, offset);
            }
        }
        StmtKind::While { condition, body } | StmtKind::DoWhile { condition, body } => {
            rewrite_types_in_expr(Some(condition), offset);
            for stmt in body {
                rewrite_types_in_stmt(stmt, offset);
            }
        }
        StmtKind::For {
            initializer,
            condition,
            step,
            body,
        } => {
            rewrite_types_in_stmt(initializer, offset);
            rewrite_types_in_expr(Some(condition), offset);
            rewrite_types_in_stmt(step, offset);
            for stmt in body {
                rewrite_types_in_stmt(stmt, offset);
            }
        }
        StmtKind::Read { .. } | StmtKind::LoopControl { .. } | StmtKind::VectorPop { .. } => {}
    }
}

fn rewrite_program(
    program: &mut Program,
    function_offset: u32,
    symbols: &Symbols,
    errors: &mut Vec<Diagnostic>,
) {
    for stmt in &mut program.body {
        rewrite_stmt(stmt, function_offset, symbols, errors);
    }
    for function in &mut program.functions {
        for stmt in &mut function.body {
            rewrite_stmt(stmt, function_offset, symbols, errors);
        }
        rewrite_expr(
            function.tail_expression.as_mut(),
            function_offset,
            symbols,
            errors,
        );
    }
}

fn rewrite_expr(
    expr: Option<&mut Expr>,
    function_offset: u32,
    symbols: &Symbols,
    errors: &mut Vec<Diagnostic>,
) {
    let Some(expr) = expr else {
        return;
    };
    let mut lookup = None;
    match &mut expr.kind {
        ExprKind::Call {
            function,
            arguments,
        } => {
            function.0 += function_offset;
            for argument in arguments {
                rewrite_expr(Some(argument), function_offset, symbols, errors);
            }
        }
        ExprKind::HostCall {
            module,
            name,
            arguments,
        } => {
            for argument in arguments {
                rewrite_expr(Some(argument), function_offset, symbols, errors);
            }
            lookup = symbols
                .get(&(module.clone(), name.clone()))
                .copied()
                .map(|id| (true, id));
        }
        ExprKind::LibraryCall {
            project,
            name,
            arguments,
        } => {
            for argument in arguments {
                rewrite_expr(Some(argument), function_offset, symbols, errors);
            }
            lookup = symbols
                .get(&(project.clone(), name.clone()))
                .copied()
                .map(|id| (false, id));
            if lookup.is_none() {
                errors.push(missing_symbol(project, name, expr.span));
            }
        }
        ExprKind::RecordLiteral { fields, .. } | ExprKind::VectorLiteral(fields) => {
            for field in fields {
                rewrite_expr(Some(field), function_offset, symbols, errors);
            }
        }
        ExprKind::EnumConstructor { payload, .. } => {
            for item in payload {
                rewrite_expr(Some(item), function_offset, symbols, errors);
            }
        }
        ExprKind::Field { value, .. }
        | ExprKind::Try { operand: value }
        | ExprKind::Parenthesized(value) => {
            rewrite_expr(Some(value), function_offset, symbols, errors);
        }
        ExprKind::Index { index, .. } | ExprKind::VectorGet { index, .. } => {
            rewrite_expr(Some(index), function_offset, symbols, errors);
        }
        ExprKind::InterpolatedString { parts } => {
            for part in parts {
                if let StringPart::Expression(inner, _) = part {
                    rewrite_expr(Some(inner), function_offset, symbols, errors);
                }
            }
        }
        ExprKind::Unary { operand, .. } => {
            rewrite_expr(Some(operand), function_offset, symbols, errors);
        }
        ExprKind::Binary { left, right, .. } => {
            rewrite_expr(Some(left), function_offset, symbols, errors);
            rewrite_expr(Some(right), function_offset, symbols, errors);
        }
        ExprKind::Binding(_)
        | ExprKind::Length { .. }
        | ExprKind::VectorPop { .. }
        | ExprKind::Integer(_)
        | ExprKind::Real(_)
        | ExprKind::Boolean(_)
        | ExprKind::String(_)
        | ExprKind::Read { .. }
        | ExprKind::Character(_) => {}
    }
    let Some((was_host_call, function)) = lookup else {
        return;
    };
    if was_host_call {
        let ExprKind::HostCall { arguments, .. } =
            std::mem::replace(&mut expr.kind, ExprKind::Integer(0))
        else {
            unreachable!("HostCall inspecionado acima");
        };
        expr.kind = ExprKind::Call {
            function,
            arguments,
        };
    } else {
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
}

fn rewrite_stmt(
    stmt: &mut Stmt,
    function_offset: u32,
    symbols: &Symbols,
    errors: &mut Vec<Diagnostic>,
) {
    let mut lookup = None;
    match &mut stmt.kind {
        StmtKind::Call {
            function,
            arguments,
        } => {
            function.0 += function_offset;
            for argument in arguments {
                rewrite_expr(Some(argument), function_offset, symbols, errors);
            }
        }
        StmtKind::HostCall {
            module,
            name,
            arguments,
        } => {
            for argument in arguments {
                rewrite_expr(Some(argument), function_offset, symbols, errors);
            }
            lookup = symbols.get(&(module.clone(), name.clone())).copied();
        }
        StmtKind::Declare { initializer, .. } => {
            rewrite_expr(initializer.as_mut(), function_offset, symbols, errors);
        }
        StmtKind::Assign { value, .. }
        | StmtKind::FieldAssign { value, .. }
        | StmtKind::IndexAssign { value, .. }
        | StmtKind::VectorPush { value, .. } => {
            rewrite_expr(Some(value), function_offset, symbols, errors);
        }
        StmtKind::Choose { value, arms } => {
            rewrite_expr(Some(value), function_offset, symbols, errors);
            for arm in arms {
                for stmt in &mut arm.body {
                    rewrite_stmt(stmt, function_offset, symbols, errors);
                }
            }
        }
        StmtKind::Write(values) => {
            for value in values {
                rewrite_expr(Some(value), function_offset, symbols, errors);
            }
        }
        StmtKind::Return { value } => {
            rewrite_expr(value.as_mut(), function_offset, symbols, errors);
        }
        StmtKind::If {
            condition,
            then_branch,
            else_branch,
        } => {
            rewrite_expr(Some(condition), function_offset, symbols, errors);
            for stmt in then_branch
                .iter_mut()
                .chain(else_branch.iter_mut().flatten())
            {
                rewrite_stmt(stmt, function_offset, symbols, errors);
            }
        }
        StmtKind::While { condition, body } | StmtKind::DoWhile { condition, body } => {
            rewrite_expr(Some(condition), function_offset, symbols, errors);
            for stmt in body {
                rewrite_stmt(stmt, function_offset, symbols, errors);
            }
        }
        StmtKind::For {
            initializer,
            condition,
            step,
            body,
        } => {
            rewrite_stmt(initializer, function_offset, symbols, errors);
            rewrite_expr(Some(condition), function_offset, symbols, errors);
            rewrite_stmt(step, function_offset, symbols, errors);
            for stmt in body {
                rewrite_stmt(stmt, function_offset, symbols, errors);
            }
        }
        StmtKind::Read { .. } | StmtKind::LoopControl { .. } | StmtKind::VectorPop { .. } => {}
    }
    let Some(function) = lookup else {
        return;
    };
    let StmtKind::HostCall { arguments, .. } = std::mem::replace(
        &mut stmt.kind,
        StmtKind::LoopControl {
            control: crate::LoopControl::Break,
        },
    ) else {
        unreachable!("HostCall inspecionado acima");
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
            span: Span::default(),
        }
    }

    fn calcular_program() -> Program {
        Program {
            record_types: vec![],
            enum_types: vec![],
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
}
