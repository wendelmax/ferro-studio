use ferro_hir::{Expr, Program, Stmt, StmtKind, Type, TypeId};
use serde::Serialize;

use crate::{LineIndex, TextEdit};

/// Prévia de uma refatoração local tipada. Os offsets das edições são UTF-16.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefactorPreview {
    pub title: String,
    pub summary: String,
    pub before: String,
    pub after: String,
    pub edits: Vec<TextEdit>,
}

/// Oferece extração para variável somente quando a seleção/cursor aponta para
/// a expressão completa que inicializa uma variável local em uma linha própria.
pub fn preview_refactor_ferro_rs(
    source: &str,
    from: u32,
    to: u32,
) -> Result<Option<RefactorPreview>, String> {
    let program = ferro_frontend::lower(source)
        .map_err(|_| "Corrija os erros de sintaxe e tipos antes de refatorar.".to_owned())?;
    let range = byte_range(source, from, to)?;
    if range.0 != range.1
        && let Some((statement, bindings)) = find_write_statement(&program, range)
        && let Some(preview) = extract_write_statement(source, &program, statement, &bindings)?
    {
        return Ok(Some(preview));
    }
    let Some((statement, expression)) = find_initializer(&program, range) else {
        return Ok(None);
    };
    let Some((name, type_name)) = extractable_binding(&program, expression) else {
        return Ok(None);
    };

    let statement_start = statement.span.start as usize;
    let line_start = source[..statement_start]
        .rfind('\n')
        .map_or(0, |newline| newline + 1);
    let indentation = &source[line_start..statement_start];
    if !indentation.chars().all(char::is_whitespace) || !source.is_char_boundary(line_start) {
        return Ok(None);
    }
    let expression_source = &source[expression.span.start as usize..expression.span.end as usize];
    let declaration = format!("{indentation}seja {name}: {type_name} = {expression_source};\n");
    let mut edits = vec![
        (line_start as u32, line_start as u32, declaration),
        (expression.span.start, expression.span.end, name.clone()),
    ];
    edits.sort_by_key(|(start, _, _)| *start);
    let updated = apply_byte_edits(source, &edits);
    if ferro_frontend::lower(&updated).is_err() {
        return Ok(None);
    }
    let index = LineIndex::new(source);
    let start_line = index.position(line_start as u32).line as usize - 1;
    let before = source
        .lines()
        .nth(start_line)
        .unwrap_or_default()
        .to_owned();
    let after = updated
        .lines()
        .skip(start_line)
        .take(2)
        .collect::<Vec<_>>()
        .join("\n");
    let text_edits = edits
        .into_iter()
        .map(|(start, end, insert)| TextEdit {
            from: index.position(start).offset as usize,
            to: index.position(end).offset as usize,
            insert,
        })
        .collect();

    Ok(Some(RefactorPreview {
        title: "Extrair para variável local".into(),
        summary: format!("A expressão será avaliada uma vez e armazenada em `{name}`."),
        before,
        after,
        edits: text_edits,
    }))
}

fn find_write_statement(
    program: &Program,
    range: (u32, u32),
) -> Option<(Stmt, Vec<ferro_hir::Binding>)> {
    fn visit(statements: &[Stmt], range: (u32, u32)) -> Option<Stmt> {
        for statement in statements {
            if (statement.span.start, statement.span.end) == range {
                return Some(statement.clone());
            }
            let found = match &statement.kind {
                StmtKind::If {
                    then_branch,
                    else_branch,
                    ..
                } => visit(then_branch, range)
                    .or_else(|| else_branch.as_deref().and_then(|body| visit(body, range))),
                StmtKind::While { body, .. } | StmtKind::DoWhile { body, .. } => visit(body, range),
                StmtKind::For {
                    initializer, body, ..
                } => visit(std::slice::from_ref(initializer), range).or_else(|| visit(body, range)),
                StmtKind::Choose { arms, .. } => {
                    arms.iter().find_map(|arm| visit(&arm.body, range))
                }
                _ => None,
            };
            if found.is_some() {
                return found;
            }
        }
        None
    }
    if let Some(statement) = visit(&program.body, range) {
        return Some((statement, program.bindings.clone()));
    }
    program.functions.iter().find_map(|function| {
        visit(&function.body, range).map(|statement| (statement, function.bindings.clone()))
    })
}

fn extract_write_statement(
    source: &str,
    program: &Program,
    statement: Stmt,
    bindings: &[ferro_hir::Binding],
) -> Result<Option<RefactorPreview>, String> {
    let StmtKind::Write(expressions) = &statement.kind else {
        return Ok(None);
    };
    if expressions.is_empty() {
        return Ok(None);
    }
    let mut parameters = Vec::new();
    for expression in expressions {
        let Some(used_bindings) = write_bindings(expression) else {
            return Ok(None);
        };
        for id in used_bindings {
            if parameters
                .iter()
                .any(|(existing, _, _): &(ferro_hir::BindingId, String, String)| *existing == id)
            {
                continue;
            }
            let binding = bindings
                .iter()
                .find(|binding| binding.id == id)
                .ok_or_else(|| {
                    "Não foi possível confirmar as entradas da função extraída.".to_owned()
                })?;
            let Some(ty) = source_type_name(binding.ty, program) else {
                return Ok(None);
            };
            parameters.push((id, binding.source_name.clone(), ty));
        }
    }
    let helper = unique_function_name(program);
    let parameters_text = parameters
        .iter()
        .map(|(_, name, ty)| format!("{name}: {ty}"))
        .collect::<Vec<_>>()
        .join(", ");
    let arguments = parameters
        .iter()
        .map(|(_, name, _)| name.clone())
        .collect::<Vec<_>>()
        .join(", ");
    let body = &source[statement.span.start as usize..statement.span.end as usize];
    let call = format!("{helper}({arguments});");
    let helper_source = format!("\nfuncao {helper}({parameters_text}) {{\n    {body}\n}}\n");
    let edits = vec![
        TextEdit {
            from: LineIndex::new(source).position(statement.span.start).offset as usize,
            to: LineIndex::new(source).position(statement.span.end).offset as usize,
            insert: call.clone(),
        },
        TextEdit {
            from: source.encode_utf16().count(),
            to: source.encode_utf16().count(),
            insert: helper_source,
        },
    ];
    let updated = apply_utf16_edits(source, &edits)?;
    if ferro_frontend::lower(&updated).is_err() {
        return Ok(None);
    }
    Ok(Some(RefactorPreview {
        title: "Extrair para função auxiliar".into(),
        summary: "A instrução selecionada será movida para uma função com entradas explícitas."
            .into(),
        before: body.trim().to_owned(),
        after: format!("{call}\nfuncao {helper}({parameters_text}) {{ … }}"),
        edits,
    }))
}

fn write_bindings(expression: &Expr) -> Option<Vec<ferro_hir::BindingId>> {
    match &expression.kind {
        ferro_hir::ExprKind::Binding(id) => Some(vec![*id]),
        ferro_hir::ExprKind::Field { value, .. } => write_bindings(value),
        _ => None,
    }
}

fn unique_function_name(program: &Program) -> String {
    let mut suffix = 0usize;
    loop {
        let candidate = if suffix == 0 {
            "extraida".to_owned()
        } else {
            format!("extraida_{suffix}")
        };
        if program
            .functions
            .iter()
            .all(|function| function.source_name != candidate)
        {
            return candidate;
        }
        suffix += 1;
    }
}

fn apply_utf16_edits(source: &str, edits: &[TextEdit]) -> Result<String, String> {
    let mut byte_edits = edits
        .iter()
        .map(|edit| {
            let from = byte_offset(source, edit.from as u32).ok_or_else(|| {
                "A edição não coincide com limites de caracteres UTF-16.".to_owned()
            })?;
            let to = byte_offset(source, edit.to as u32).ok_or_else(|| {
                "A edição não coincide com limites de caracteres UTF-16.".to_owned()
            })?;
            Ok((from as u32, to as u32, edit.insert.clone()))
        })
        .collect::<Result<Vec<_>, String>>()?;
    byte_edits.sort_by_key(|(start, _, _)| *start);
    Ok(apply_byte_edits(source, &byte_edits))
}

fn byte_range(source: &str, from: u32, to: u32) -> Result<(u32, u32), String> {
    if from > to {
        return Err("A seleção de refatoração é inválida.".into());
    }
    let start = byte_offset(source, from)
        .ok_or("A seleção não coincide com limites de caracteres UTF-16.")?;
    let end = byte_offset(source, to)
        .ok_or("A seleção não coincide com limites de caracteres UTF-16.")?;
    Ok((start as u32, end as u32))
}

fn byte_offset(source: &str, utf16_offset: u32) -> Option<usize> {
    let mut utf16 = 0u32;
    for (byte, ch) in source.char_indices() {
        if utf16 == utf16_offset {
            return Some(byte);
        }
        utf16 += ch.len_utf16() as u32;
        if utf16 > utf16_offset {
            return None;
        }
    }
    (utf16 == utf16_offset).then_some(source.len())
}

fn find_initializer(program: &Program, range: (u32, u32)) -> Option<(&Stmt, &Expr)> {
    fn in_statements(statements: &[Stmt], range: (u32, u32)) -> Option<(&Stmt, &Expr)> {
        for statement in statements {
            if let StmtKind::Declare {
                initializer: Some(expression),
                ..
            } = &statement.kind
                && ((expression.span.start, expression.span.end) == range
                    || (range.0 == range.1
                        && expression.span.start <= range.0
                        && range.0 <= expression.span.end))
            {
                return Some((statement, expression));
            }
            let nested = match &statement.kind {
                StmtKind::If {
                    then_branch,
                    else_branch,
                    ..
                } => in_statements(then_branch, range).or_else(|| {
                    else_branch
                        .as_deref()
                        .and_then(|body| in_statements(body, range))
                }),
                StmtKind::While { body, .. } | StmtKind::DoWhile { body, .. } => {
                    in_statements(body, range)
                }
                StmtKind::For {
                    initializer, body, ..
                } => in_statements(std::slice::from_ref(initializer), range)
                    .or_else(|| in_statements(body, range)),
                StmtKind::Choose { arms, .. } => {
                    arms.iter().find_map(|arm| in_statements(&arm.body, range))
                }
                _ => None,
            };
            if nested.is_some() {
                return nested;
            }
        }
        None
    }
    in_statements(&program.body, range).or_else(|| {
        program
            .functions
            .iter()
            .find_map(|function| in_statements(&function.body, range))
    })
}

fn extractable_binding(program: &Program, expression: &Expr) -> Option<(String, String)> {
    if expression.ty == Type::Unit {
        return None;
    }
    let type_name = source_type_name(expression.ty, program)?;
    let existing_names = program
        .bindings
        .iter()
        .chain(
            program
                .functions
                .iter()
                .flat_map(|function| function.bindings.iter()),
        )
        .map(|candidate| candidate.source_name.as_str())
        .collect::<std::collections::HashSet<_>>();
    let mut suffix = 0usize;
    let name = loop {
        let candidate = if suffix == 0 {
            "extraido".to_owned()
        } else {
            format!("extraido_{suffix}")
        };
        if !existing_names.contains(candidate.as_str()) {
            break candidate;
        }
        suffix += 1;
    };
    Some((name, type_name))
}

fn source_type_name(ty: Type, program: &Program) -> Option<String> {
    Some(match ty {
        Type::Unit => "vazio".into(),
        Type::Integer => "inteiro".into(),
        Type::Real => "real".into(),
        Type::Boolean => "logico".into(),
        Type::String => "cadeia".into(),
        Type::Resource(ferro_hir::ResourceKind::Image) => "recurso<imagem>".into(),
        Type::Resource(ferro_hir::ResourceKind::Sound) => "recurso<som>".into(),
        Type::Character => "caracter".into(),
        Type::VectorInteger => "vetor<inteiro>".into(),
        Type::VectorReal => "vetor<real>".into(),
        Type::VectorBoolean => "vetor<logico>".into(),
        Type::VectorString => "vetor<cadeia>".into(),
        Type::VectorCharacter => "vetor<caracter>".into(),
        Type::Record(TypeId(id)) => program
            .record_types
            .iter()
            .find(|item| item.id.0 == id)?
            .name
            .clone(),
        Type::VectorRecord(TypeId(id)) => format!(
            "vetor<{}>",
            program
                .record_types
                .iter()
                .find(|item| item.id.0 == id)?
                .name
        ),
        Type::Enum(TypeId(id)) => program
            .enum_types
            .iter()
            .find(|item| item.id.0 == id)?
            .name
            .clone(),
        Type::VectorEnum(TypeId(id)) => format!(
            "vetor<{}>",
            program.enum_types.iter().find(|item| item.id.0 == id)?.name
        ),
        // Não movemos um tipo genérico para uma função sem seus limites.
        Type::TypeParameter(_) => return None,
    })
}

fn apply_byte_edits(source: &str, edits: &[(u32, u32, String)]) -> String {
    let mut output = source.to_owned();
    for (from, to, insert) in edits.iter().rev() {
        output.replace_range(*from as usize..*to as usize, insert);
    }
    output
}
