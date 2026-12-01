//! Exportação de uma tela desktop (`.design` + code-behind) para um projeto
//! Cargo com [Slint](https://slint.dev) (ADR 0018, seção 6, Fase 6).
//!
//! O projeto gerado tem a interface em `ui/<Janela>.slint`, compilada pelo
//! `build.rs` com `slint-build`, e o `src/main.rs` com o code-behind traduzido
//! pelo `ferro-rust` e um adaptador que liga cada callback do Slint ao handler:
//! lê a janela da UI, chama a função e escreve o resultado de volta, como a VM
//! faz na IDE.

use ferro_hir::{Program, Type};
use ferro_tela::slint::{self, DataField, DataRecord, DataType};

/// Um projeto Cargo de tela pronto para gravar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenCargoProject {
    pub package_name: String,
    /// Arquivos do projeto, com o caminho relativo à pasta dele.
    pub files: Vec<(String, String)>,
    /// Imagens usadas pela tela, relativas à pasta do `.design`: devem ser
    /// copiadas para `ui/`, no mesmo caminho relativo.
    pub images: Vec<String>,
}

const SLINT_VERSION: &str = "1";
const SLINT_PACKAGE: &str = "slint";
const SLINT_BUILD_PACKAGE: &str = "slint-build";

/// Os serviços do sistema no programa exportado, com a dependência de cada
/// um. O comportamento segue o da IDE: `mensagem` e `confirmar` mostram caixas
/// do sistema, os diálogos de arquivo devolvem `Opcao`, `colar` devolve
/// `Nenhum` quando não há texto, e uma notificação que falha não para a tela.
type ScreenService = (&'static str, &'static str, &'static str, &'static str);
const SERVICES: &[ScreenService] = &[
    (
        "Dialogo",
        "rfd",
        "0.15",
        r#"
mod __ferro_dialogo {
    fn caixa(texto: &str) -> rfd::MessageDialog {
        rfd::MessageDialog::new().set_title("Mensagem").set_description(texto)
    }

    pub fn mensagem(texto: &str) {
        caixa(texto).set_level(rfd::MessageLevel::Info).show();
    }

    pub fn confirmar(texto: &str) -> bool {
        matches!(
            caixa(texto)
                .set_title("Confirmar")
                .set_buttons(rfd::MessageButtons::YesNo)
                .show(),
            rfd::MessageDialogResult::Yes
        )
    }

    /// `"*.txt;*.csv"` (o `Filtro` do `<DialogoArquivo>`) em extensões.
    fn arquivo(titulo: &str, filtro: &str) -> rfd::FileDialog {
        let extensoes: Vec<String> = filtro
            .split(';')
            .map(|parte| parte.trim().trim_start_matches('*').trim_start_matches('.').to_owned())
            .filter(|extensao| !extensao.is_empty() && extensao != "*")
            .collect();
        let dialogo = rfd::FileDialog::new().set_title(titulo);
        if extensoes.is_empty() {
            dialogo
        } else {
            let nome = extensoes.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(", ");
            dialogo.add_filter(nome, &extensoes)
        }
    }

    pub fn abrir_arquivo(titulo: &str, filtro: &str) -> Option<String> {
        arquivo(titulo, filtro).pick_file().map(|caminho| caminho.display().to_string())
    }

    pub fn salvar_arquivo(titulo: &str, filtro: &str) -> Option<String> {
        arquivo(titulo, filtro).save_file().map(|caminho| caminho.display().to_string())
    }
}
"#,
    ),
    (
        "AreaTransferencia",
        "arboard",
        "3",
        r#"
mod __ferro_area_transferencia {
    pub fn copiar(texto: &str) {
        if let Ok(mut area) = arboard::Clipboard::new() {
            let _ = area.set_text(texto.to_owned());
        }
    }

    pub fn colar() -> Option<String> {
        arboard::Clipboard::new().ok()?.get_text().ok()
    }
}
"#,
    ),
    (
        "Notificacao",
        "notify-rust",
        "4",
        r#"
mod __ferro_notificacao {
    pub fn mostrar(titulo: &str, texto: &str) {
        let _ = notify_rust::Notification::new().summary(titulo).body(texto).show();
    }
}
"#,
    ),
];

/// Serviços que o code-behind usa, pelo lexer (comentários não contam).
fn used_services(code: &str) -> Vec<&'static ScreenService> {
    let names: Vec<&str> = SERVICES.iter().map(|(name, ..)| *name).collect();
    let uses = ferro_frontend::module_uses(code, &names);
    SERVICES
        .iter()
        .filter(|(name, ..)| uses.iter().any(|(module, _)| module == name))
        .collect()
}

pub(crate) fn reserves_dependency_alias(alias: &str) -> bool {
    [SLINT_PACKAGE, SLINT_BUILD_PACKAGE]
        .into_iter()
        .chain(SERVICES.iter().map(|&(_, package, ..)| package))
        // Cargo converte hífens em underscores ao expor o nome ao Rust.
        .any(|package| alias == package.replace('-', "_"))
}

fn data_type(ty: Type, program: &Program, path: &mut Vec<String>) -> Result<DataType, String> {
    let record = |id| {
        program
            .record_types
            .iter()
            .find(|definition| definition.id == id)
            .ok_or_else(|| "registro desconhecido".to_string())
    };
    Ok(match ty {
        Type::Integer => DataType::Int,
        Type::Real => DataType::Float,
        Type::Boolean => DataType::Bool,
        Type::String => DataType::String,
        Type::VectorInteger => DataType::List(Box::new(DataType::Int)),
        Type::VectorReal => DataType::List(Box::new(DataType::Float)),
        Type::VectorBoolean => DataType::List(Box::new(DataType::Bool)),
        Type::VectorString => DataType::List(Box::new(DataType::String)),
        Type::Record(id) => {
            let definition = record(id)?;
            DataType::Struct(
                definition.name.clone(),
                data_fields(definition, program, path)?,
            )
        }
        Type::VectorRecord(id) => {
            let definition = record(id)?;
            DataType::List(Box::new(DataType::Struct(
                definition.name.clone(),
                data_fields(definition, program, path)?,
            )))
        }
        _ => {
            return Err(format!(
                "O campo `{}` dos dados tem um tipo que a exportação para Slint ainda não aceita (use inteiro, real, logico, cadeia, registros e vetores deles).",
                path.join(".")
            ));
        }
    })
}

fn data_fields(
    definition: &ferro_hir::RecordDef,
    program: &Program,
    path: &mut Vec<String>,
) -> Result<Vec<DataField>, String> {
    definition
        .fields
        .iter()
        .map(|field| {
            path.push(field.name.clone());
            let ty = data_type(field.ty, program, path);
            path.pop();
            Ok(DataField {
                name: field.name.clone(),
                ty: ty?,
            })
        })
        .collect()
}

/// O registro de `Dados` da tela, com os tipos do code-behind.
fn data_record(program: &Program, window: &str) -> Result<Option<DataRecord>, String> {
    let Some(window) = program.record_types.iter().rfind(|r| r.name == window) else {
        return Ok(None);
    };
    let Some(field) = window.fields.iter().find(|f| f.name == "dados") else {
        return Ok(None);
    };
    let mut path = vec!["dados".to_owned()];
    match data_type(field.ty, program, &mut path)? {
        DataType::Struct(name, fields) => Ok(Some(DataRecord { name, fields })),
        _ => Ok(None),
    }
}

/// Componente `.slint` de uma tela, com os tipos de `Dados` lidos do
/// code-behind, sem traduzir o código para Rust: é o que o executor dos apps
/// gerados (e a IDE) carregam no interpretador do Slint, com o código rodando
/// na VM.
pub fn screen_slint(design_source: &str, code_source: &str) -> Result<slint::SlintScreen, String> {
    let (document, screen) = parse_screen(design_source)?;
    let window = &screen.window.name;
    let options = ferro_tela::codebehind::lower_options(design_source);
    let program = ferro_frontend::lower_with(code_source, &options).map_err(|diagnostics| {
        render_errors(code_source, &format!("{window}.fer"), &diagnostics)
    })?;
    let data = data_record(&program, window)?;
    Ok(slint::export_screen(&document, &screen, data.as_ref()))
}

/// Gera somente a interface Slint a partir do code-behind já ligado.
pub fn screen_slint_analyzed(
    design_source: &str,
    program: &Program,
) -> Result<slint::SlintScreen, String> {
    let (document, screen) = parse_screen(design_source)?;
    let data = data_record(program, &screen.window.name)?;
    Ok(slint::export_screen(&document, &screen, data.as_ref()))
}

fn parse_screen(
    design_source: &str,
) -> Result<(ferro_tela::Document, ferro_tela::codebehind::ScreenType), String> {
    let document = ferro_tela::parse(design_source).map_err(|diagnostics| {
        render_errors(
            design_source,
            "tela.design",
            std::slice::from_ref(&diagnostics),
        )
    })?;
    let (screen, design_diagnostics) = ferro_tela::codebehind::screen_type(&document);
    if design_diagnostics
        .iter()
        .any(|d| d.severity == ferro_hir::Severity::Error)
    {
        return Err(render_errors(
            design_source,
            "tela.design",
            &design_diagnostics,
        ));
    }
    Ok((document, screen))
}

fn render_errors(source: &str, file: &str, diagnostics: &[ferro_hir::Diagnostic]) -> String {
    diagnostics
        .iter()
        .map(|diagnostic| diagnostic.render(source, file))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Uma tela já conferida e traduzida, pronta para entrar no projeto.
struct Prepared {
    document: ferro_tela::Document,
    screen: ferro_tela::codebehind::ScreenType,
    program: Program,
    code: String,
    data: Option<DataRecord>,
    window: String,
}

fn prepare(design_source: &str, code_source: &str) -> Result<Prepared, String> {
    prepare_with_namespaces(design_source, code_source, &[])
}

fn prepare_with_namespaces(
    design_source: &str,
    code_source: &str,
    namespaces: &[ferro_frontend::Namespace],
) -> Result<Prepared, String> {
    let document = ferro_tela::parse(design_source).map_err(|diagnostics| {
        render_errors(
            design_source,
            "tela.design",
            std::slice::from_ref(&diagnostics),
        )
    })?;
    let (screen, design_diagnostics) = ferro_tela::codebehind::screen_type(&document);
    if design_diagnostics
        .iter()
        .any(|d| d.severity == ferro_hir::Severity::Error)
    {
        return Err(render_errors(
            design_source,
            "tela.design",
            &design_diagnostics,
        ));
    }
    let window = screen.window.name.clone();
    let file = format!("{window}.fer");
    let mut options = ferro_tela::codebehind::lower_options(design_source);
    options.namespaces = namespaces.to_vec();
    let program = ferro_frontend::lower_with(code_source, &options)
        .map_err(|diagnostics| render_errors(code_source, &file, &diagnostics))?;
    let generated = crate::export_screen_code(code_source, &options)
        .map_err(|diagnostics| render_errors(code_source, &file, &diagnostics))?;
    let data = data_record(&program, &window)?;
    // O código gerado termina com um `main` vazio (o code-behind não tem
    // `inicio`); o adaptador traz o `main` da janela.
    let code = generated.code;
    let code = code
        .trim_end()
        .strip_suffix("fn main() {\n}")
        .unwrap_or(&code)
        .trim_end()
        .to_owned();
    Ok(Prepared {
        document,
        screen,
        program,
        code,
        data,
        window,
    })
}

fn check_callbacks(prepared: &Prepared, callbacks: &[String]) -> Result<(), String> {
    for handler in callbacks {
        if !prepared
            .program
            .functions
            .iter()
            .any(|f| f.source_name == *handler)
        {
            return Err(format!(
                "A tela liga o evento a `{handler}`, mas o code-behind não tem essa função."
            ));
        }
    }
    Ok(())
}

fn cargo_files(
    package_name: &str,
    dependencies: &str,
    root_slint: &str,
    description: &str,
    files: &str,
) -> Vec<(String, String)> {
    let cargo_toml = format!(
        "{}\n[dependencies]\n{SLINT_PACKAGE} = \"{SLINT_VERSION}\"\n{dependencies}\n[build-dependencies]\n{SLINT_BUILD_PACKAGE} = \"{SLINT_VERSION}\"\n",
        crate::cargo_package_header(package_name)
    );
    let build_rs = format!(
        "fn main() {{\n    slint_build::compile(\"ui/{root_slint}\").expect(\"a interface da tela não compilou\");\n}}\n"
    );
    let readme = format!(
        "# {package_name}\n\nProjeto Rust gerado pelo Ferro Studio a partir {description}.\n\n## Como executar\n\n```bash\ncargo run\n```\n\nA primeira compilação baixa e compila o Slint e leva alguns minutos.\n\n## Arquivos\n\n{files}\nPara mudar a tela ou o código, edite o projeto no Ferro Studio e exporte de novo.\n\n## Licença do Slint\n\nA interface usa o [Slint](https://slint.dev), distribuído sob GPLv3, sob a *Royalty-free License* ou sob licença comercial. Para distribuir este programa sem as obrigações da GPLv3, siga a *Royalty-free License* do Slint, que pede a atribuição \"Made with Slint\" (por exemplo, na tela Sobre ou na documentação). Confira o texto vigente em <https://slint.dev/terms-and-conditions> antes de publicar.\n"
    );
    vec![
        ("Cargo.toml".into(), cargo_toml),
        ("build.rs".into(), build_rs),
        ("README.md".into(), readme),
    ]
}

/// Projeto Cargo de uma tela. `name` vira o nome do pacote. Erros de sintaxe
/// ou de tipo no `.design` ou no code-behind, e recursos que a exportação
/// ainda não traduz, voltam como texto para mostrar ao aluno. Uma tela que
/// usa `Telas` precisa das outras: use [`export_project_cargo_project`].
pub fn export_screen_cargo_project(
    design_source: &str,
    code_source: &str,
    name: &str,
) -> Result<ScreenCargoProject, String> {
    if !ferro_frontend::module_uses(code_source, &["Telas"]).is_empty() {
        return export_project_cargo_project(&[(design_source, code_source)], None, name);
    }
    let prepared = prepare(design_source, code_source)?;
    let window = prepared.window.clone();
    let exported =
        slint::export_screen(&prepared.document, &prepared.screen, prepared.data.as_ref());
    check_callbacks(&prepared, &exported.callbacks)?;
    let adapter = slint::rust_adapter(
        &prepared.document,
        &prepared.screen,
        prepared.data.as_ref(),
        &exported,
        &crate::rust_name,
    );
    let code = &prepared.code;
    let services = used_services(code_source);
    let runtime: String = services.iter().map(|(_, _, _, code)| *code).collect();
    let main_rs = format!(
        "// Gerado pelo Ferro Studio a partir de {window}.fer e {window}.design.\n#![allow(dead_code, non_camel_case_types, non_snake_case, unused)]\n{code}\n{runtime}{adapter}"
    );
    let dependencies: String = services
        .iter()
        .map(|(_, package, version, _)| format!("{package} = \"{version}\"\n"))
        .collect();

    let package_name = crate::cargo_package_name(name);
    let mut files = cargo_files(
        &package_name,
        &dependencies,
        &format!("{window}.slint"),
        &format!("da tela `{window}`"),
        &format!(
            "- `ui/{window}.slint`: a interface, traduzida do `.design`.\n- `src/main.rs`: o code-behind traduzido para Rust e o adaptador que liga os eventos da interface às funções da tela.\n"
        ),
    );
    files.insert(2, (format!("ui/{window}.slint"), exported.slint));
    files.insert(3, ("src/main.rs".into(), main_rs));
    Ok(ScreenCargoProject {
        package_name,
        files,
        images: exported.images,
    })
}

fn module_name(window: &str) -> String {
    format!("tela_{window}")
}

/// Projeto Cargo com todas as telas de um projeto desktop (ADR 0018, Emenda
/// 5): cada tela vira um módulo Rust e um componente Slint, e `Telas.abrir`
/// abre a outra janela. `screens` traz o `.design` e o código de cada tela;
/// `initial` é a `JanelaInicial` do `.projeto` (sem ela, a primeira tela).
/// As imagens voltam com o caminho relativo à pasta do projeto.
pub fn export_project_cargo_project(
    screens: &[(&str, &str)],
    initial: Option<&str>,
    name: &str,
) -> Result<ScreenCargoProject, String> {
    let unnamed: Vec<_> = screens
        .iter()
        .map(|&(design, code)| ("", design, code))
        .collect();
    export_workspace_screen_crate(&unnamed, initial, name, &[], "")
}

pub(crate) fn export_workspace_screen_crate(
    screens: &[(&str, &str, &str)],
    initial: Option<&str>,
    name: &str,
    namespaces: &[ferro_frontend::Namespace],
    path_dependencies: &str,
) -> Result<ScreenCargoProject, String> {
    let prepared = screens
        .iter()
        .map(|(_, design, code)| prepare_with_namespaces(design, code, namespaces))
        .collect::<Result<Vec<_>, _>>()?;
    let Some(first) = prepared.first() else {
        return Err("O projeto não tem telas para exportar.".into());
    };
    // JanelaInicial no manifesto aponta para o arquivo; o adaptador usa
    // o Nome declarado em <Janela>, que não precisa ser igual.
    let initial = initial.map_or(first.window.as_str(), |initial| {
        screens
            .iter()
            .zip(&prepared)
            .find(|((name, _, _), _)| !name.is_empty() && *name == initial)
            .map_or(initial, |(_, screen)| screen.window.as_str())
    });
    if !prepared.iter().any(|p| p.window == initial) {
        return Err(format!(
            "A janela inicial `{initial}` não está entre as telas do projeto."
        ));
    }
    for (index, item) in prepared.iter().enumerate() {
        if prepared[..index]
            .iter()
            .any(|other| other.window == item.window)
        {
            return Err(format!("Duas telas se chamam `{}`.", item.window));
        }
    }

    let mut structs: Vec<(String, String, String)> = Vec::new();
    let mut slint_files = Vec::new();
    let mut modules = String::new();
    let mut images = Vec::new();
    for (item, (_, _, code_source)) in prepared.iter().zip(screens) {
        let exported =
            slint::export_screen_in_project(&item.document, &item.screen, item.data.as_ref());
        check_callbacks(item, &exported.callbacks)?;
        for (struct_name, text) in &exported.structs {
            match structs.iter().find(|(name, _, _)| name == struct_name) {
                Some((_, existing, owner)) if existing != text => {
                    return Err(format!(
                        "O registro `{struct_name}` é diferente nas telas `{owner}` e `{}`: na exportação, um registro com o mesmo nome precisa ter os mesmos campos em todas as telas.",
                        item.window
                    ));
                }
                Some(_) => {}
                None => structs.push((struct_name.clone(), text.clone(), item.window.clone())),
            }
        }
        let mut links = Vec::new();
        for (target, callback) in ferro_frontend::screen_opens(code_source) {
            let Some(other) = prepared.iter().find(|p| p.window == target) else {
                return Err(format!(
                    "A tela `{}` abre `{target}`, mas o projeto não tem essa tela.",
                    item.window
                ));
            };
            let data = match &callback {
                Some(callback) => {
                    check_answer(item, other, callback)?;
                    other.data.clone()
                }
                None => None,
            };
            links.push(slint::ScreenOpenLink {
                screen: target.clone(),
                module: format!("crate::{}", module_name(&target)),
                data,
                callback,
            });
        }
        let adapter = slint::rust_screen_module(
            &item.document,
            &item.screen,
            item.data.as_ref(),
            &exported,
            &crate::rust_name,
            &links,
        );
        let _ = std::fmt::Write::write_fmt(
            &mut modules,
            format_args!(
                "\n/// A tela `{}`: {}.fer traduzido e o adaptador dela.\nmod {} {{\nuse super::*;\n{}\n{adapter}}}\n",
                item.window,
                item.window,
                module_name(&item.window),
                item.code
            ),
        );
        slint_files.push((format!("ui/{}.slint", item.window), exported.slint));
        for image in exported.images {
            if !images.contains(&image) {
                images.push(image);
            }
        }
    }

    let all_code: String = screens
        .iter()
        .map(|(_, _, code)| *code)
        .collect::<Vec<_>>()
        .join("\n");
    let services = used_services(&all_code);
    let runtime: String = services.iter().map(|(_, _, _, code)| *code).collect();
    let telas = slint::TELAS_RUNTIME;
    let main_rs = format!(
        "// Gerado pelo Ferro Studio a partir das telas do projeto.\n#![allow(dead_code, non_camel_case_types, non_snake_case, unused)]\n\nslint::include_modules!();\n#[allow(unused_imports)]\nuse slint::Model as _;\n{runtime}{telas}{modules}\nfn main() -> Result<(), slint::PlatformError> {{\n    {}::mostrar(None, None)?;\n    slint::run_event_loop()\n}}\n",
        module_name(initial)
    );
    let mut dependencies: String = services
        .iter()
        .map(|(_, package, version, _)| format!("{package} = \"{version}\"\n"))
        .collect();
    dependencies.push_str(path_dependencies);

    let mut app =
        String::from("// Gerado pelo Ferro Studio: reúne as telas do projeto para o build.rs.\n\n");
    let mut list = String::from("- `ui/app.slint`: reúne as telas para o `build.rs`.\n");
    if !structs.is_empty() {
        let names: Vec<&str> = structs.iter().map(|(name, _, _)| name.as_str()).collect();
        let _ = std::fmt::Write::write_fmt(
            &mut app,
            format_args!("export {{ {} }} from \"dados.slint\";\n", names.join(", ")),
        );
        let text: String = structs
            .iter()
            .map(|(_, text, _)| format!("{text}\n"))
            .collect::<Vec<_>>()
            .join("\n");
        slint_files.push((
            "ui/dados.slint".into(),
            format!("// Gerado pelo Ferro Studio: os registros de dados das telas.\n\n{text}"),
        ));
        list.push_str("- `ui/dados.slint`: os registros de dados, compartilhados pelas telas.\n");
    }
    for item in &prepared {
        let _ = std::fmt::Write::write_fmt(
            &mut app,
            format_args!(
                "export {{ {} }} from \"{}.slint\";\n",
                item.window, item.window
            ),
        );
        let _ = std::fmt::Write::write_fmt(
            &mut list,
            format_args!(
                "- `ui/{}.slint`: a tela `{}`, traduzida do `.design`.\n",
                item.window, item.window
            ),
        );
    }
    list.push_str("- `src/main.rs`: um módulo por tela, com o code-behind traduzido para Rust e o adaptador que liga os eventos às funções e abre as outras telas.\n");

    let package_name = crate::cargo_package_name(name);
    let mut files = cargo_files(
        &package_name,
        &dependencies,
        "app.slint",
        &format!("das telas do projeto (janela inicial `{initial}`)"),
        &list,
    );
    files.insert(2, ("ui/app.slint".into(), app));
    let mut at = 3;
    for file in slint_files {
        files.insert(at, file);
        at += 1;
    }
    files.insert(at, ("src/main.rs".into(), main_rs));
    Ok(ScreenCargoProject {
        package_name,
        files,
        images,
    })
}

/// A função de retorno de `caller` recebe o `Dados` de `target`: a forma do
/// registro precisa ser a mesma nas duas telas, como na execução.
fn check_answer(caller: &Prepared, target: &Prepared, callback: &str) -> Result<(), String> {
    let program = &caller.program;
    let answer = program
        .functions
        .iter()
        .find(|f| f.source_name == callback)
        .and_then(|f| f.bindings.get(1))
        .map(|binding| binding.ty)
        .and_then(|ty| match ty {
            Type::Enum(id) => program.enum_types.iter().find(|e| e.id == id),
            _ => None,
        })
        .and_then(|definition| match definition.builtin {
            Some(ferro_hir::BuiltinEnum::Option(inner)) => Some(inner),
            _ => None,
        });
    let given = answer
        .map(|ty| ferro_hir::type_shape(ty, &program.record_types, &program.enum_types))
        .unwrap_or_default();
    let expected = target
        .program
        .record_types
        .iter()
        .find(|r| Some(&r.name) == target.data.as_ref().map(|d| &d.name))
        .map(|record| {
            ferro_hir::type_shape(
                Type::Record(record.id),
                &target.program.record_types,
                &target.program.enum_types,
            )
        });
    match expected {
        Some(expected) if expected == given => Ok(()),
        Some(expected) => Err(format!(
            "A tela `{}` recebe `{expected}`, mas `{}` entrega `{given}` em `Telas.abrir`: declare o mesmo registro, com os mesmos campos e tipos, nas duas telas.",
            target.window, caller.window
        )),
        None => Err(format!(
            "A tela `{}` não tem `Dados`: para receber os dados de `Telas.abrir`, acrescente `Dados=\"...\"` na `<Janela>` dela.",
            target.window
        )),
    }
}
