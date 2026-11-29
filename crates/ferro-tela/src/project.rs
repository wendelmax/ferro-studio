//! Projeto desktop Ferro: o manifesto `.ferproj` e o modelo *Aplicativo
//! Desktop FERRO* (ADR 0018, seção 1).
//!
//! O manifesto usa a mesma marcação do `.design`, como o `.csproj` do Visual
//! Studio:
//!
//! ```xml
//! <Projeto Nome="Meu App" Versao="0.1.0" JanelaInicial="JanelaPrincipal" Formato="1" />
//! ```

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ferro_hir::{Diagnostic, Span};

use crate::ast::{Attribute, Document};
use crate::value;

/// Extensão do manifesto, sem o ponto.
pub const MANIFEST_EXTENSION: &str = ferro_formatos::extension(ferro_formatos::Kind::Manifest);
/// Pasta das imagens e ícones do projeto.
pub const RESOURCES_DIR: &str = "recursos";
/// Nome da janela criada pelo modelo.
pub const DEFAULT_WINDOW: &str = "JanelaPrincipal";
/// Extensão da pasta de uma tela (Emenda 6): `JanelaPrincipal.tela/` guarda
/// `JanelaPrincipal.design` e `JanelaPrincipal.fer`.
pub const SCREEN_FOLDER_EXTENSION: &str = "tela";
/// Tamanho máximo do nome do projeto, em caracteres.
pub const MAX_NAME_CHARS: usize = 64;

const ATTRIBUTES: &[&str] = &[
    "Nome",
    "Versao",
    "JanelaInicial",
    "Icone",
    "Permissoes",
    "Formato",
];

/// Serviços do sistema que um projeto desktop pode pedir em `Permissoes`
/// (ADR 0018, Fase 5). Uma tela só usa os serviços que o projeto declara.
pub const PERMISSIONS: &[&str] = &["Arquivos", "Dialogo", "AreaTransferencia", "Notificacao"];

/// Conteúdo de um `.ferproj` válido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    /// Nome da janela aberta ao executar: o arquivo `<JanelaInicial>.design`.
    pub start_window: String,
    pub start_window_span: Span,
    pub icon: Option<String>,
    /// Serviços do sistema declarados em `Permissoes`, na ordem do arquivo.
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ManifestAnalysis {
    pub manifest: Option<Manifest>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Lê e valida um `.ferproj`. Erros de sintaxe e de estrutura impedem o
/// manifesto; avisos não.
pub fn analyze_manifest(source: &str) -> ManifestAnalysis {
    let document = match crate::parse(source) {
        Ok(document) => document,
        Err(diagnostic) => {
            return ManifestAnalysis {
                manifest: None,
                diagnostics: vec![diagnostic],
            };
        }
    };
    let mut diagnostics = Vec::new();
    let manifest = manifest(&document, &mut diagnostics);
    let has_errors = diagnostics
        .iter()
        .any(|d| d.severity == ferro_hir::Severity::Error);
    ManifestAnalysis {
        manifest: if has_errors { None } else { manifest },
        diagnostics,
    }
}

fn manifest(document: &Document, diagnostics: &mut Vec<Diagnostic>) -> Option<Manifest> {
    let root = &document.root;
    if root.name.text != "Projeto" {
        diagnostics.push(Diagnostic::error(
            "projeto.expected-project",
            format!(
                "O elemento raiz de um .ferproj é `<Projeto>`, mas encontrei `<{}>`",
                root.name.text
            ),
            root.name.span,
        ));
        return None;
    }
    if let Some(child) = root.elements().next() {
        diagnostics.push(Diagnostic::error(
            "projeto.children-not-allowed",
            "`<Projeto>` não contém outros elementos nesta versão",
            child.name.span,
        ));
    }
    if let Some(text) = root.texts().next() {
        diagnostics.push(Diagnostic::error(
            "projeto.unexpected-text",
            "Texto solto não é permitido dentro de `<Projeto>`",
            text.span,
        ));
    }

    let mut seen = HashSet::new();
    for attribute in &root.attributes {
        let name = attribute.name.text.as_str();
        if !ATTRIBUTES.contains(&name) {
            let mut diagnostic = Diagnostic::error(
                "projeto.unknown-attribute",
                format!("`<Projeto>` não tem o atributo `{name}`"),
                attribute.name.span,
            );
            if let Some(same) = ATTRIBUTES.iter().find(|a| a.eq_ignore_ascii_case(name)) {
                diagnostic =
                    diagnostic.with_help(format!("Os atributos começam com maiúscula: `{same}`."));
            }
            diagnostics.push(diagnostic);
        } else if !seen.insert(name) {
            diagnostics.push(Diagnostic::error(
                "projeto.duplicate-attribute",
                format!("O atributo `{name}` aparece mais de uma vez"),
                attribute.name.span,
            ));
        }
    }

    if let Some(format) = root.attribute("Formato")
        && format.value.trim() != crate::CURRENT_VERSION.to_string()
    {
        diagnostics.push(Diagnostic::error(
            "projeto.unsupported-version",
            format!(
                "`Formato=\"{}\"` não é suportado; a versão atual é {}",
                format.value,
                crate::CURRENT_VERSION
            ),
            format.value_span,
        ));
    }

    let name = required(root.attribute("Nome"), "Nome", root.name.span, diagnostics)
        .and_then(|attribute| check_name(attribute, diagnostics));

    let version = match root.attribute("Versao") {
        Some(attribute) if is_version(&attribute.value) => attribute.value.clone(),
        Some(attribute) => {
            diagnostics.push(
                Diagnostic::error(
                    "projeto.invalid-version",
                    format!("Versão inválida: \"{}\"", attribute.value),
                    attribute.value_span,
                )
                .with_help("Use três números separados por ponto, como \"0.1.0\"."),
            );
            String::new()
        }
        None => "0.1.0".to_owned(),
    };

    let start = required(
        root.attribute("JanelaInicial"),
        "JanelaInicial",
        root.name.span,
        diagnostics,
    )
    .and_then(|attribute| {
        if value::is_identifier(&attribute.value) {
            Some(attribute)
        } else {
            diagnostics.push(
                Diagnostic::error(
                    "projeto.invalid-window-name",
                    format!("Nome de janela inválido: \"{}\"", attribute.value),
                    attribute.value_span,
                )
                .with_help(
                    "Use o nome do arquivo .design sem a extensão, como \"JanelaPrincipal\".",
                ),
            );
            None
        }
    });

    let icon = root.attribute("Icone").and_then(|attribute| {
        if is_resource_path(&attribute.value) {
            Some(attribute.value.clone())
        } else {
            diagnostics.push(Diagnostic::error(
                "projeto.invalid-path",
                "O caminho do ícone deve ser relativo à pasta do projeto e não pode usar `..`",
                attribute.value_span,
            ));
            None
        }
    });

    let permissions = root
        .attribute("Permissoes")
        .map(|attribute| permissions(attribute, diagnostics))
        .unwrap_or_default();

    Some(Manifest {
        name: name?,
        version,
        start_window: start?.value.clone(),
        start_window_span: start?.value_span,
        icon,
        permissions,
    })
}

/// `Permissoes="Dialogo,AreaTransferencia"`: serviços conhecidos, sem
/// repetição. Um nome parecido com um serviço ganha a sugestão.
fn permissions(attribute: &Attribute, diagnostics: &mut Vec<Diagnostic>) -> Vec<String> {
    let mut out = Vec::new();
    for raw in attribute.value.split(',') {
        let name = raw.trim();
        if name.is_empty() {
            continue;
        }
        if !PERMISSIONS.contains(&name) {
            let close = PERMISSIONS.iter().find(|known| {
                known.eq_ignore_ascii_case(name)
                    || known.to_lowercase().starts_with(&name.to_lowercase())
            });
            let mut diagnostic = Diagnostic::error(
                "projeto.unknown-permission",
                format!("`{name}` não é um serviço que o projeto possa pedir"),
                attribute.value_span,
            )
            .with_help(format!("Serviços: {}.", PERMISSIONS.join(", ")));
            if let Some(known) = close {
                diagnostic = diagnostic.with_help(format!(
                    "Quis dizer `{known}`? Serviços: {}.",
                    PERMISSIONS.join(", ")
                ));
            }
            diagnostics.push(diagnostic);
        } else if out.iter().any(|seen| seen == name) {
            diagnostics.push(Diagnostic::warning(
                "projeto.duplicate-permission",
                format!("A permissão `{name}` aparece mais de uma vez"),
                attribute.value_span,
            ));
        } else {
            out.push(name.to_owned());
        }
    }
    out
}

fn required<'a>(
    attribute: Option<&'a Attribute>,
    name: &str,
    span: Span,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<&'a Attribute> {
    if attribute.is_none() {
        diagnostics.push(Diagnostic::error(
            "projeto.missing-attribute",
            format!("Falta o atributo obrigatório `{name}` em `<Projeto>`"),
            span,
        ));
    }
    attribute
}

fn check_name(attribute: &Attribute, diagnostics: &mut Vec<Diagnostic>) -> Option<String> {
    match validate_project_name(&attribute.value) {
        Ok(()) => Some(attribute.value.clone()),
        Err(message) => {
            diagnostics.push(Diagnostic::error(
                "projeto.invalid-name",
                message,
                attribute.value_span,
            ));
            None
        }
    }
}

/// Confere se a tela `JanelaInicial` está entre os `.design` do projeto
/// (caminhos relativos à pasta do projeto, como `JanelaPrincipal.design` ou
/// `JanelaPrincipal.tela/JanelaPrincipal.design`).
pub fn check_start_window(manifest: &Manifest, design_files: &[&str]) -> Option<Diagnostic> {
    let start = manifest.start_window.as_str();
    let found = design_files.iter().any(|path| {
        let path = Path::new(path);
        path.extension()
            .is_some_and(|ext| ext == crate::FILE_EXTENSION)
            && path.file_stem().is_some_and(|stem| stem == start)
    });
    if found {
        return None;
    }
    Some(
        Diagnostic::error(
            "projeto.missing-start-window",
            format!(
                "A janela inicial `{start}` não existe na pasta do projeto (`{start}.{SCREEN_FOLDER_EXTENSION}`)"
            ),
            manifest.start_window_span,
        )
        .with_help("Crie a tela ou escolha em `JanelaInicial` uma tela que já exista."),
    )
}

/// Regras do nome exibido do projeto.
pub fn validate_project_name(name: &str) -> Result<(), String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("O nome do projeto não pode ficar vazio".to_owned());
    }
    if trimmed.chars().count() > MAX_NAME_CHARS {
        return Err(format!(
            "O nome do projeto pode ter no máximo {MAX_NAME_CHARS} caracteres"
        ));
    }
    if trimmed.chars().any(char::is_control) {
        return Err("O nome do projeto não pode ter quebras de linha nem tabulações".to_owned());
    }
    if file_stem(trimmed).is_empty() {
        return Err("O nome do projeto precisa ter ao menos uma letra ou um dígito".to_owned());
    }
    Ok(())
}

/// Nome de arquivo derivado do nome do projeto: minúsculas sem acento,
/// dígitos e `-` (`"Meu App 2"` → `"meu-app-2"`).
pub fn file_stem(name: &str) -> String {
    let mut out = String::new();
    let mut pending_dash = false;
    for c in name.chars() {
        let mapped = strip_accent(c.to_lowercase().next().unwrap_or(c));
        if mapped.is_ascii_alphanumeric() {
            if pending_dash && !out.is_empty() {
                out.push('-');
            }
            pending_dash = false;
            out.push(mapped);
        } else {
            pending_dash = true;
        }
    }
    out
}

fn strip_accent(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

fn is_version(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 6 && p.bytes().all(|b| b.is_ascii_digit()))
}

fn is_resource_path(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    !(normalized.is_empty()
        || normalized.starts_with('/')
        || normalized.as_bytes().get(1) == Some(&b':')
        || normalized.split('/').any(|part| part == ".."))
}

/// Um arquivo do modelo, com caminho relativo à pasta do projeto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateFile {
    pub path: String,
    pub content: String,
}

/// Arquivos e pastas que o modelo *Aplicativo Desktop FERRO* cria.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    pub files: Vec<TemplateFile>,
    pub directories: Vec<String>,
}

/// Projeto de exemplo que o aluno pode criar já pronto (tela e código).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExampleProject {
    pub id: &'static str,
    /// Nome sugerido para o projeto.
    pub name: &'static str,
    pub description: &'static str,
    /// Arquivos da pasta do projeto, além do manifesto.
    pub files: &'static [(&'static str, &'static str)],
}

/// Exemplos de projeto desktop.
pub const EXAMPLE_PROJECTS: &[ExampleProject] = &[
    ExampleProject {
        id: "contador",
        name: "Contador",
        description: "Um botão que soma 1 e um rótulo que mostra a contagem com {dados.contagem}.",
        files: &[
            (
                "JanelaPrincipal.tela/JanelaPrincipal.design",
                include_str!("../assets/exemplos/contador/JanelaPrincipal.design"),
            ),
            (
                "JanelaPrincipal.tela/JanelaPrincipal.fer",
                include_str!("../assets/exemplos/contador/JanelaPrincipal.fer"),
            ),
        ],
    },
    ExampleProject {
        id: "estudos",
        name: "Diário de Estudos",
        description: "Projeto completo com três telas: abas, tabela, menus, seletores de data e hora, temporizador e uma tela que devolve dados.",
        files: &[
            (
                "JanelaPrincipal.tela/JanelaPrincipal.design",
                include_str!(
                    "../assets/exemplos/estudos/JanelaPrincipal.tela/JanelaPrincipal.design"
                ),
            ),
            (
                "JanelaPrincipal.tela/JanelaPrincipal.fer",
                include_str!("../assets/exemplos/estudos/JanelaPrincipal.tela/JanelaPrincipal.fer"),
            ),
            (
                "NovaMateria.tela/NovaMateria.design",
                include_str!("../assets/exemplos/estudos/NovaMateria.tela/NovaMateria.design"),
            ),
            (
                "NovaMateria.tela/NovaMateria.fer",
                include_str!("../assets/exemplos/estudos/NovaMateria.tela/NovaMateria.fer"),
            ),
            (
                "Sobre.tela/Sobre.design",
                include_str!("../assets/exemplos/estudos/Sobre.tela/Sobre.design"),
            ),
            (
                "Sobre.tela/Sobre.fer",
                include_str!("../assets/exemplos/estudos/Sobre.tela/Sobre.fer"),
            ),
        ],
    },
];

/// Modelo de um projeto de exemplo, com o nome escolhido no manifesto.
pub fn example_template(id: &str, name: &str) -> Result<Template, String> {
    validate_project_name(name)?;
    let example = EXAMPLE_PROJECTS
        .iter()
        .find(|example| example.id == id)
        .ok_or_else(|| {
            let ids: Vec<_> = EXAMPLE_PROJECTS.iter().map(|e| e.id).collect();
            format!(
                "Exemplo desconhecido: `{id}`. Exemplos: {}.",
                ids.join(", ")
            )
        })?;
    let name = name.trim();
    let manifest = format!(
        "<Projeto Nome=\"{}\" Versao=\"0.1.0\" JanelaInicial=\"{DEFAULT_WINDOW}\" />\n",
        escape(name, false)
    );
    let mut files = vec![TemplateFile {
        path: format!("{}.{MANIFEST_EXTENSION}", file_stem(name)),
        content: crate::format_source(&manifest).unwrap_or(manifest),
    }];
    files.extend(example.files.iter().map(|(path, content)| TemplateFile {
        path: (*path).to_owned(),
        content: (*content).to_owned(),
    }));
    // A pasta de recursos e a pasta de cada tela do exemplo.
    let mut directories = vec![RESOURCES_DIR.to_owned()];
    for (path, _) in example.files {
        if let Some((folder, _)) = path.rsplit_once('/')
            && !directories.iter().any(|d| d == folder)
        {
            directories.push(folder.to_owned());
        }
    }
    Ok(Template { files, directories })
}

/// Monta o modelo *Aplicativo Desktop FERRO* para um projeto com este nome.
///
/// O modelo cria o manifesto, a pasta de recursos e a tela inicial na pasta
/// `JanelaPrincipal.tela`, com o desenho e o código (ADR 0018, Emenda 6).
pub fn desktop_template(name: &str) -> Result<Template, String> {
    validate_project_name(name)?;
    let name = name.trim();
    let manifest = format!(
        "<Projeto Nome=\"{}\" Versao=\"0.1.0\" JanelaInicial=\"{DEFAULT_WINDOW}\" />\n",
        escape(name, false)
    );
    let canonical = |source: String| {
        crate::format_source(&source).map_err(|d| format!("modelo inválido: {}", d.message))
    };
    let mut files = vec![TemplateFile {
        path: format!("{}.{MANIFEST_EXTENSION}", file_stem(name)),
        content: canonical(manifest)?,
    }];
    files.extend(screen_template(DEFAULT_WINDOW, name)?);
    Ok(Template {
        files,
        directories: vec![
            RESOURCES_DIR.to_owned(),
            screen_folder(DEFAULT_WINDOW).to_owned(),
        ],
    })
}

/// O `.ferproj` com `module` acrescentado em `Permissoes`, no fim da lista.
/// Sem mudança se o serviço já está lá; erro se o serviço não existe ou se o
/// manifesto tem erro de sintaxe.
pub fn add_permission(manifest_source: &str, module: &str) -> Result<String, String> {
    if !PERMISSIONS.contains(&module) {
        return Err(format!(
            "`{module}` não é um serviço que o projeto possa pedir. Serviços: {}.",
            PERMISSIONS.join(", ")
        ));
    }
    let analysis = analyze_manifest(manifest_source);
    let Some(manifest) = analysis.manifest else {
        return Err("Corrija os erros do .ferproj antes de acrescentar a permissão.".into());
    };
    if manifest.permissions.iter().any(|p| p == module) {
        return Ok(manifest_source.to_owned());
    }
    let mut permissions = manifest.permissions;
    permissions.push(module.to_owned());
    crate::edit::edit_source(
        manifest_source,
        &[crate::edit::Edit::SetAttribute {
            path: Vec::new(),
            name: "Permissoes".into(),
            value: permissions.join(","),
        }],
    )
    .map_err(|error| error.to_string())
}

/// Nome da pasta de uma tela: `JanelaPrincipal` → `JanelaPrincipal.tela`.
pub fn screen_folder(name: &str) -> String {
    format!("{name}.{SCREEN_FOLDER_EXTENSION}")
}

/// Nome da tela de uma pasta `Nome.tela`; `None` para outras pastas.
pub fn screen_of_folder(folder: &str) -> Option<&str> {
    folder
        .strip_suffix(SCREEN_FOLDER_EXTENSION)?
        .strip_suffix('.')
        .filter(|name| !name.is_empty())
}

/// Uma tela nova, relativa à pasta do projeto: `Nome.tela/Nome.design` com
/// uma janela vazia e `Nome.tela/Nome.fer` com o cabeçalho do código.
/// `title` é o título da janela, guardado como texto.
pub fn screen_template(name: &str, title: &str) -> Result<Vec<TemplateFile>, String> {
    validate_screen_name(name)?;
    let design = format!(
        "<Janela Nome=\"{name}\" Titulo=\"{}\" Largura=\"400\" Altura=\"300\">\n\
         <!-- Arraste controles da caixa de ferramentas para a janela. -->\n\
         <Rotulo Nome=\"lblBoasVindas\" X=\"16\" Y=\"16\" Texto=\"Olá! Esta é a sua primeira tela.\" />\n\
         </Janela>\n",
        escape(title, true)
    );
    let design =
        crate::format_source(&design).map_err(|d| format!("modelo inválido: {}", d.message))?;
    let folder = screen_folder(name);
    Ok(vec![
        TemplateFile {
            path: format!("{folder}/{name}.{}", crate::FILE_EXTENSION),
            content: design,
        },
        TemplateFile {
            path: format!("{folder}/{name}.fer"),
            content: code_behind_template(name),
        },
    ])
}

/// Nome de tela: começa com letra e tem só letras, dígitos e `_`, porque vira
/// o nome do registro da janela no código.
pub fn validate_screen_name(name: &str) -> Result<(), String> {
    let mut chars = name.chars();
    let starts = chars.next().is_some_and(char::is_alphabetic);
    if !starts || !chars.all(|c| c.is_alphanumeric() || c == '_') {
        return Err(format!(
            "`{name}` não serve de nome de tela: use letras, dígitos e `_`, começando com letra (ex.: TelaPrincipal)."
        ));
    }
    Ok(())
}

/// Cabeçalho do code-behind de uma tela nova, igual ao que o designer cria.
pub fn code_behind_template(window: &str) -> String {
    format!(
        "// Código da tela {window}. Cada evento ligado na tela chama uma função\n\
         // que recebe a janela e devolve a janela atualizada.\n"
    )
}

/// Os arquivos de uma tela no disco.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenFiles {
    pub name: String,
    pub design: PathBuf,
    /// O `.fer` da tela, que pode ainda não existir.
    pub code: PathBuf,
}

/// Pasta do projeto de um `.design`: a pasta dele, ou a de cima quando ele
/// está na pasta da própria tela (`Nome.tela/Nome.design`).
pub fn project_folder_of(design: &Path) -> &Path {
    let folder = design.parent().unwrap_or(Path::new(""));
    let in_own_folder = folder
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(screen_of_folder)
        .is_some_and(|name| design.file_stem().is_some_and(|stem| stem == name));
    if in_own_folder {
        folder.parent().unwrap_or(Path::new(""))
    } else {
        folder
    }
}

/// A tela `name` na pasta do projeto: `name.tela/name.design` ou, numa tela
/// solta, `name.design` com o `name.fer` ao lado.
pub fn find_screen(project: &Path, name: &str) -> Option<ScreenFiles> {
    let folder = project.join(screen_folder(name));
    let design = folder.join(format!("{name}.{}", crate::FILE_EXTENSION));
    if design.is_file() {
        return Some(ScreenFiles {
            name: name.to_owned(),
            design,
            code: folder.join(format!("{name}.fer")),
        });
    }
    let design = project.join(format!("{name}.{}", crate::FILE_EXTENSION));
    design.is_file().then(|| ScreenFiles {
        name: name.to_owned(),
        code: project.join(format!("{name}.fer")),
        design,
    })
}

/// As telas da pasta do projeto, em ordem de nome. Quando a mesma tela existe
/// em pasta e solta, vale a pasta.
pub fn list_screens(project: &Path) -> Vec<ScreenFiles> {
    let Ok(entries) = std::fs::read_dir(project) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let file_name = path.file_name()?.to_str()?;
            if path.is_dir() {
                screen_of_folder(file_name).map(str::to_owned)
            } else if path.extension()? == crate::FILE_EXTENSION {
                path.file_stem()?.to_str().map(str::to_owned)
            } else {
                None
            }
        })
        .collect();
    names.sort();
    names.dedup();
    names
        .iter()
        .filter_map(|name| find_screen(project, name))
        .collect()
}

/// Escapa texto para um valor de atributo. Com `braces`, também escapa as
/// chaves, que num atributo de texto do `.design` abririam um vínculo.
fn escape(text: &str, braces: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '"' => out.push_str("&quot;"),
            '{' if braces => out.push_str("\\{"),
            '}' if braces => out.push_str("\\}"),
            other => out.push(other),
        }
    }
    out
}
