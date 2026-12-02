mod format;
mod lexer;
mod lower;
mod parser;

pub use format::{WhitespaceEdit, format, format_with};

/// Usos `Modulo.funcao` dos módulos pedidos, na ordem do texto, pelo lexer:
/// comentários e cadeias não contam. Serve, por exemplo, para conferir as
/// permissões de uma tela sem compilar o programa.
pub fn module_uses(source: &str, modules: &[&str]) -> Vec<(String, ferro_hir::Span)> {
    let (tokens, _) = lexer::lex(source);
    tokens
        .windows(3)
        .enumerate()
        .filter_map(|(index, window)| {
            let after_dot = index > 0 && tokens[index - 1].kind == lexer::Kind::Dot;
            match (&window[0].kind, &window[1].kind, &window[2].kind) {
                (lexer::Kind::Ident(module), lexer::Kind::Dot, lexer::Kind::Ident(_))
                    if !after_dot && modules.contains(&module.as_str()) =>
                {
                    Some((module.clone(), window[0].span))
                }
                _ => None,
            }
        })
        .collect()
}
/// As chamadas `Telas.abrir` do código, pelo lexer: o nome da tela e a função
/// de retorno, quando há (ADR 0018, Emenda 5). A exportação usa para ligar as
/// telas do projeto; os nomes são textos literais, conferidos na análise.
pub fn screen_opens(source: &str) -> Vec<(String, Option<String>)> {
    use lexer::Kind;
    let (tokens, _) = lexer::lex(source);
    let mut opens = Vec::new();
    let mut index = 0;
    while index + 4 < tokens.len() {
        let is_open = matches!(&tokens[index].kind, Kind::Ident(m) if m == "Telas")
            && tokens[index + 1].kind == Kind::Dot
            && matches!(&tokens[index + 2].kind, Kind::Ident(n) if n == "abrir")
            && tokens[index + 3].kind == Kind::LParen
            && (index == 0 || tokens[index - 1].kind != Kind::Dot);
        if !is_open {
            index += 1;
            continue;
        }
        let Kind::String {
            decoded: screen, ..
        } = &tokens[index + 4].kind
        else {
            index += 1;
            continue;
        };
        let mut depth = 0usize;
        let mut commas = 0;
        let mut last_text = None;
        let mut cursor = index + 3;
        while cursor < tokens.len() {
            match &tokens[cursor].kind {
                // Um registro (`Materia { nome: "", meta: 60 }`) ou um vetor
                // no argumento tem vírgulas e textos que não são da chamada.
                Kind::LParen | Kind::LBrace | Kind::LBracket => depth += 1,
                Kind::RBrace | Kind::RBracket => depth = depth.saturating_sub(1),
                Kind::RParen => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                Kind::Comma if depth == 1 => commas += 1,
                Kind::String { decoded, .. } if depth == 1 => last_text = Some(decoded.clone()),
                _ => {}
            }
            cursor += 1;
        }
        opens.push((screen.clone(), if commas == 2 { last_text } else { None }));
        index = cursor;
    }
    opens
}

/// Troca o nome de uma tela no código (ADR 0018, Emenda 6): o tipo da janela
/// (`tela: Antiga`) e o nome em `Telas.abrir("Antiga", ...)`. Campos
/// (`t.Antiga`), comentários e outras cadeias ficam como estão.
pub fn rename_screen(source: &str, old: &str, new: &str) -> String {
    use lexer::Kind;
    let (tokens, _) = lexer::lex(source);
    let mut edits: Vec<(ferro_hir::Span, String)> = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let after_dot = index > 0 && tokens[index - 1].kind == Kind::Dot;
        match &token.kind {
            Kind::Ident(name) if name == old && !after_dot => {
                edits.push((token.span, new.to_owned()));
            }
            Kind::String { decoded, .. } if decoded == old && index >= 4 => {
                let opens = matches!(&tokens[index - 4].kind, Kind::Ident(m) if m == "Telas")
                    && tokens[index - 3].kind == Kind::Dot
                    && matches!(&tokens[index - 2].kind, Kind::Ident(n) if n == "abrir")
                    && tokens[index - 1].kind == Kind::LParen;
                if opens {
                    edits.push((token.span, format!("\"{new}\"")));
                }
            }
            _ => {}
        }
    }
    let mut out = source.to_owned();
    for (span, text) in edits.into_iter().rev() {
        out.replace_range(span.start as usize..span.end as usize, &text);
    }
    out
}

pub use lower::{
    ExternalField, ExternalRecord, ExternalType, LowerOptions, Namespace, NamespaceConstant,
    NamespaceFunction, NamespaceType, NamespaceTypeKind, NamespaceValue, declared_functions,
    declared_namespace, has_entry, lower, lower_with, lower_with_warnings,
};
