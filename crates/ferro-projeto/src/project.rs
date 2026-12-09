//! Projetos Ferro: o manifesto `.projeto` e os modelos *Aplicativo Desktop
//! FERRO* (ADR 0018, seção 1) e *Jogo 2D FERRO* (ADR 0022, seção 1).
//!
//! O manifesto usa a mesma marcação do `.design`, como o `.csproj` do Visual
//! Studio. Um aplicativo desktop abre uma tela:
//!
//! ```xml
//! <Projeto Nome="Meu App" Versao="0.1.0" JanelaInicial="JanelaPrincipal" Formato="1" />
//! ```
//!
//! Um jogo roda o `.fer` de `Entrada`, com a janela descrita em `<Janela>`:
//!
//! ```xml
//! <Projeto Tipo="Jogo" Nome="Meu Jogo" Versao="0.1.0" Entrada="principal.fer" Formato="1">
//!     <Janela Titulo="Meu Primeiro Jogo" Largura="800" Altura="600" Fps="60" />
//! </Projeto>
//! ```

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ferro_hir::{Diagnostic, Span};

use ferro_tela::ast::{Attribute, Document};
use ferro_tela::value;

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
    "Tipo",
    "Nome",
    "Versao",
    "JanelaInicial",
    "Entrada",
    "Icone",
    "Permissoes",
    "Formato",
    "Finalidade",
];

const WINDOW_ATTRIBUTES: &[&str] = &["Titulo", "Largura", "Altura", "Fps"];

/// Pastas de recursos de um jogo (ADR 0022): imagens, sons e fontes.
pub const GAME_RESOURCE_DIRS: &[&str] = &["recursos/sprites", "recursos/sons", "recursos/fontes"];
/// Arquivo com o ciclo do jogo criado pelo modelo.
pub const DEFAULT_GAME_ENTRY: &str = "principal.fer";

/// O tipo do projeto, em `Tipo`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectKind {
    /// Aplicativo com telas (o padrão): abre a `JanelaInicial`.
    Desktop,
    /// Jogo 2D: roda o `.fer` de `Entrada` com a janela de `<Janela>`.
    Game,
    /// Biblioteca (sem janela inicial, sem jogo).
    Library,
    /// Aplicativo de console (CLI elaborada): roda o `.fer` de `Entrada` no
    /// terminal, sem janela nem multimídia, usando as bibliotecas.
    Console,
}

/// A finalidade de um projeto biblioteca.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// Regras puras: sem Graficos, Teclado, Mouse nem Sons.
    Logic,
    /// Inventário de imagens e sons, por constantes tipadas.
    Resources,
    /// Componentes de jogo: desenham e leem a entrada (HUD, animações,
    /// entidades), sobre as regras e os recursos.
    Game,
}

/// Tipo de recurso declarado em `<Recurso>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceKind {
    Image,
    Sound,
}

/// Um recurso declarado no manifesto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceDecl {
    pub name: String,
    pub path: String,
    pub kind: ResourceKind,
}

/// A janela de um jogo, do elemento `<Janela>` (com os valores padrão para o
/// que faltar).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameWindow {
    pub title: String,
    pub width: i32,
    pub height: i32,
    pub fps: i32,
}

/// O que só um jogo tem.
/// Um aplicativo de console: o `.fer` com `inicio`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleProject {
    /// Relativo à pasta do projeto.
    pub entry: String,
    pub entry_span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameProject {
    /// O `.fer` com o ciclo do jogo, relativo à pasta do projeto.
    pub entry: String,
    pub entry_span: Span,
    pub window: GameWindow,
}

/// Serviços do sistema que um projeto desktop pode pedir em `Permissoes`
/// (ADR 0018, Fase 5). Uma tela só usa os serviços que o projeto declara.
pub const PERMISSIONS: &[&str] = &["Arquivos", "Dialogo", "AreaTransferencia", "Notificacao"];

/// Conteúdo de um `.projeto` válido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub kind: ProjectKind,
    pub purpose: Option<Purpose>,
    pub name: String,
    pub version: String,
    /// Num aplicativo desktop, a janela aberta ao executar: o arquivo
    /// `<JanelaInicial>.design`. Vazio num jogo.
    pub start_window: String,
    pub start_window_span: Span,
    pub icon: Option<String>,
    /// Serviços do sistema declarados em `Permissoes`, na ordem do arquivo.
    pub permissions: Vec<String>,
    /// Entrada e janela, num jogo.
    pub game: Option<GameProject>,
    /// Entrada, num aplicativo de console.
    pub console: Option<ConsoleProject>,
    pub references: Vec<String>,
    pub resources: Vec<ResourceDecl>,
}

#[derive(Debug, Clone)]
pub struct ManifestAnalysis {
    pub manifest: Option<Manifest>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Lê e valida um `.projeto`. Erros de sintaxe e de estrutura impedem o
/// manifesto; avisos não.
pub fn analyze_manifest(source: &str) -> ManifestAnalysis {
    let document = match ferro_tela::parse(source) {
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
                "O elemento raiz de um .projeto é `<Projeto>`, mas encontrei `<{}>`",
                root.name.text
            ),
            root.name.span,
        ));
        return None;
    }
    let kind = match root.attribute("Tipo") {
        None => ProjectKind::Desktop,
        Some(attribute) => match attribute.value.trim() {
            "Desktop" => ProjectKind::Desktop,
            "Jogo" => ProjectKind::Game,
            "Biblioteca" => ProjectKind::Library,
            "Console" => ProjectKind::Console,
            other => {
                diagnostics.push(
                    Diagnostic::error(
                        "projeto.invalid-kind",
                        format!("Tipo de projeto desconhecido: \"{other}\""),
                        attribute.value_span,
                    )
                    .with_help("Use `Tipo=\"Desktop\"`, `Tipo=\"Jogo\"`, `Tipo=\"Console\"` ou `Tipo=\"Biblioteca\"`."),
                );
                ProjectKind::Desktop
            }
        },
    };
    let mut window_element = None;
    let mut references: Vec<String> = Vec::new();
    let mut resources: Vec<ResourceDecl> = Vec::new();
    let mut seen_references: HashSet<String> = HashSet::new();
    let mut seen_resources: HashSet<String> = HashSet::new();

    for child in root.elements() {
        if child.name.text == "Janela" && kind == ProjectKind::Game && window_element.is_none() {
            window_element = Some(child);
        } else if child.name.text == "Janela" && kind == ProjectKind::Game {
            diagnostics.push(Diagnostic::error(
                "projeto.duplicate-window",
                "Um jogo tem um só `<Janela>`",
                child.name.span,
            ));
        } else if child.name.text == "Janela" {
            diagnostics.push(
                Diagnostic::error(
                    "projeto.window-not-allowed",
                    "`<Janela>` só existe em projetos de jogo",
                    child.name.span,
                )
                .with_help("Num aplicativo desktop, cada janela é uma tela (`.design`)."),
            );
        } else if child.name.text == "Referencia" {
            if let Some(attr) = child.attribute("Projeto") {
                let key = attr.value.trim().to_owned();
                if key.is_empty() || !value::is_identifier(&key) {
                    diagnostics.push(Diagnostic::error(
                        "projeto.invalid-reference",
                        format!("Referência de projeto inválida: \"{}\"", attr.value),
                        attr.value_span,
                    ));
                } else if !seen_references.insert(key.clone()) {
                    diagnostics.push(Diagnostic::error(
                        "projeto.duplicate-reference",
                        format!("A referência `{key}` aparece mais de uma vez"),
                        attr.value_span,
                    ));
                } else {
                    references.push(key);
                }
            } else {
                diagnostics.push(Diagnostic::error(
                    "projeto.missing-attribute",
                    "Falta o atributo obrigatório `Projeto` em `<Referencia>`",
                    child.name.span,
                ));
            }
            if let Some(text) = child.texts().next() {
                diagnostics.push(Diagnostic::error(
                    "projeto.unexpected-text",
                    "Texto solto não é permitido dentro de `<Referencia>`",
                    text.span,
                ));
            }
        } else if child.name.text == "Recurso" {
            let name_attr = child.attribute("Nome");
            let file_attr = child.attribute("Arquivo");
            let type_attr = child.attribute("Tipo");
            if name_attr.is_none() {
                diagnostics.push(Diagnostic::error(
                    "projeto.missing-attribute",
                    "Falta o atributo obrigatório `Nome` em `<Recurso>`",
                    child.name.span,
                ));
            }
            if file_attr.is_none() {
                diagnostics.push(Diagnostic::error(
                    "projeto.missing-attribute",
                    "Falta o atributo obrigatório `Arquivo` em `<Recurso>`",
                    child.name.span,
                ));
            }
            if type_attr.is_none() {
                diagnostics.push(Diagnostic::error(
                    "projeto.missing-attribute",
                    "Falta o atributo obrigatório `Tipo` em `<Recurso>`",
                    child.name.span,
                ));
            }
            if let (Some(name_attr), Some(file_attr), Some(type_attr)) =
                (name_attr, file_attr, type_attr)
            {
                let name = name_attr.value.trim().to_owned();
                let path = file_attr.value.trim().to_owned();
                let kind_str = type_attr.value.trim();
                let kind = match kind_str {
                    "Imagem" => Some(ResourceKind::Image),
                    "Som" => Some(ResourceKind::Sound),
                    _ => None,
                };
                if kind.is_none() {
                    diagnostics.push(Diagnostic::error(
                        "projeto.invalid-resource-type",
                        format!("Tipo de recurso inválido: \"{}\"", type_attr.value),
                        type_attr.value_span,
                    ));
                }
                if !is_resource_path(&path) {
                    diagnostics.push(Diagnostic::error(
                        "projeto.invalid-resource-path",
                        format!("Caminho de recurso inválido: \"{}\"", file_attr.value),
                        file_attr.value_span,
                    ));
                }
                if let Some(k) = kind {
                    if !seen_resources.insert(name.clone()) {
                        diagnostics.push(Diagnostic::error(
                            "projeto.duplicate-resource",
                            format!("O recurso `{name}` aparece mais de uma vez"),
                            name_attr.value_span,
                        ));
                    } else {
                        resources.push(ResourceDecl {
                            name,
                            path,
                            kind: k,
                        });
                    }
                }
            }
            if let Some(text) = child.texts().next() {
                diagnostics.push(Diagnostic::error(
                    "projeto.unexpected-text",
                    "Texto solto não é permitido dentro de `<Recurso>`",
                    text.span,
                ));
            }
        } else {
            diagnostics.push(Diagnostic::error(
                "projeto.unknown-child",
                format!("`<Projeto>` não contém `<{}>`", child.name.text),
                child.name.span,
            ));
        }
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
        && format.value.trim() != ferro_tela::CURRENT_VERSION.to_string()
    {
        diagnostics.push(Diagnostic::error(
            "projeto.unsupported-version",
            format!(
                "`Formato=\"{}\"` não é suportado; a versão atual é {}",
                format.value,
                ferro_tela::CURRENT_VERSION
            ),
            format.value_span,
        ));
    }

    let purpose = if kind == ProjectKind::Library {
        match root.attribute("Finalidade") {
            None => {
                diagnostics.push(Diagnostic::error(
                    "projeto.missing-purpose",
                    "Falta o atributo obrigatório `Finalidade` em `<Projeto>` quando `Tipo=\"Biblioteca\"`",
                    root.name.span,
                ));
                None
            }
            Some(attribute) => match attribute.value.trim() {
                "Logica" => Some(Purpose::Logic),
                "Recursos" => Some(Purpose::Resources),
                "Jogo" => Some(Purpose::Game),
                other => {
                    diagnostics.push(
                        Diagnostic::error(
                            "projeto.invalid-purpose",
                            format!("Finalidade de projeto desconhecida: \"{other}\""),
                            attribute.value_span,
                        )
                        .with_help(
                            "Use `Finalidade=\"Logica\"`, `Finalidade=\"Jogo\"` ou `Finalidade=\"Recursos\"`.",
                        ),
                    );
                    None
                }
            },
        }
    } else {
        if let Some(attr) = root.attribute("Finalidade") {
            diagnostics.push(Diagnostic::error(
                "projeto.invalid-purpose",
                "`Finalidade` só vale em projetos do tipo `Biblioteca`",
                attr.name.span,
            ));
        }
        None
    };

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

    // Atributos de um tipo usados no outro.
    match kind {
        ProjectKind::Desktop => {
            if let Some(found) = root.attribute("Entrada") {
                diagnostics.push(Diagnostic::error(
                    "projeto.attribute-for-other-kind",
                    "`Entrada` só vale em um jogo ou aplicativo de console (`Tipo=\"Jogo\"` ou `Tipo=\"Console\"`)",
                    found.name.span,
                ));
            }
        }
        ProjectKind::Game | ProjectKind::Console => {
            if let Some(found) = root.attribute("JanelaInicial") {
                diagnostics.push(Diagnostic::error(
                    "projeto.attribute-for-other-kind",
                    "`JanelaInicial` só vale em um aplicativo desktop",
                    found.name.span,
                ));
            }
        }
        ProjectKind::Library => {
            if let Some(found) = root.attribute("Entrada") {
                diagnostics.push(Diagnostic::error(
                    "projeto.attribute-for-other-kind",
                    "`Entrada` só vale em um jogo ou aplicativo de console (`Tipo=\"Jogo\"` ou `Tipo=\"Console\"`)",
                    found.name.span,
                ));
            }
            if let Some(found) = root.attribute("JanelaInicial") {
                diagnostics.push(Diagnostic::error(
                    "projeto.attribute-for-other-kind",
                    "`JanelaInicial` só vale em um aplicativo desktop",
                    found.name.span,
                ));
            }
        }
    }

    let game = (kind == ProjectKind::Game)
        .then(|| game(root, window_element, name.as_deref(), diagnostics))
        .flatten();

    let console = (kind == ProjectKind::Console)
        .then(|| entry(root, diagnostics))
        .flatten()
        .map(|(entry, entry_span)| ConsoleProject { entry, entry_span });

    let start = if kind != ProjectKind::Desktop {
        None
    } else {
        required(
            root.attribute("JanelaInicial"),
            "JanelaInicial",
            root.name.span,
            diagnostics,
        )
    }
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

    let (start_window, start_window_span) = match kind {
        ProjectKind::Desktop => (start?.value.clone(), start?.value_span),
        ProjectKind::Game | ProjectKind::Library | ProjectKind::Console => {
            (String::new(), root.name.span)
        }
    };
    if (kind == ProjectKind::Game && game.is_none())
        || (kind == ProjectKind::Console && console.is_none())
    {
        return None;
    }
    Some(Manifest {
        kind,
        purpose,
        name: name?,
        version,
        start_window,
        start_window_span,
        icon,
        permissions,
        game,
        console,
        references,
        resources,
    })
}

/// `Entrada` e `<Janela>` de um jogo.
fn game(
    root: &ferro_tela::ast::Element,
    window: Option<&ferro_tela::ast::Element>,
    name: Option<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<GameProject> {
    let (entry_path, entry_span) = entry(root, diagnostics)?;
    let mut game_window = GameWindow {
        title: name.unwrap_or("Jogo").to_owned(),
        width: 800,
        height: 600,
        fps: 60,
    };
    if let Some(window) = window {
        let mut seen = HashSet::new();
        for attribute in &window.attributes {
            let attr = attribute.name.text.as_str();
            if !WINDOW_ATTRIBUTES.contains(&attr) {
                diagnostics.push(
                    Diagnostic::error(
                        "projeto.unknown-window-attribute",
                        format!("`<Janela>` não tem o atributo `{attr}`"),
                        attribute.name.span,
                    )
                    .with_help(format!("Atributos: {}.", WINDOW_ATTRIBUTES.join(", "))),
                );
            } else if !seen.insert(attr) {
                diagnostics.push(Diagnostic::error(
                    "projeto.duplicate-attribute",
                    format!("O atributo `{attr}` aparece mais de uma vez"),
                    attribute.name.span,
                ));
            }
        }
        if let Some(title) = window.attribute("Titulo") {
            game_window.title = title.value.clone();
        }
        let number = |attr: &str, min: i32, max: i32, diagnostics: &mut Vec<Diagnostic>| {
            let attribute = window.attribute(attr)?;
            match attribute.value.trim().parse::<i32>() {
                Ok(n) if (min..=max).contains(&n) => Some(n),
                _ => {
                    diagnostics.push(Diagnostic::error(
                        "projeto.invalid-window-value",
                        format!(
                            "`{attr}` precisa ser um número inteiro de {min} a {max} (recebeu \"{}\")",
                            attribute.value
                        ),
                        attribute.value_span,
                    ));
                    None
                }
            }
        };
        if let Some(width) = number("Largura", 100, 3840, diagnostics) {
            game_window.width = width;
        }
        if let Some(height) = number("Altura", 100, 2160, diagnostics) {
            game_window.height = height;
        }
        if let Some(fps) = number("Fps", 1, 240, diagnostics) {
            game_window.fps = fps;
        }
    }
    Some(GameProject {
        entry: entry_path,
        entry_span,
        window: game_window,
    })
}

/// O `.fer` de `Entrada` (jogo ou console), relativo à pasta do projeto.
fn entry(
    root: &ferro_tela::ast::Element,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<(String, Span)> {
    let entry = required(
        root.attribute("Entrada"),
        "Entrada",
        root.name.span,
        diagnostics,
    )?;
    let path = entry.value.trim();
    if !is_resource_path(path) || !path.ends_with(".fer") {
        diagnostics.push(
            Diagnostic::error(
                "projeto.invalid-entry",
                format!("Entrada inválida: \"{}\"", entry.value),
                entry.value_span,
            )
            .with_help("Use o caminho de um arquivo .fer dentro da pasta do projeto, como \"principal.fer\"."),
        );
        return None;
    }
    Some((path.to_owned(), entry.value_span))
}

impl Manifest {
    /// O `.fer` de `Entrada` de um jogo ou aplicativo de console.
    pub fn entry(&self) -> Option<(&str, Span)> {
        self.game
            .as_ref()
            .map(|game| (game.entry.as_str(), game.entry_span))
            .or_else(|| {
                self.console
                    .as_ref()
                    .map(|console| (console.entry.as_str(), console.entry_span))
            })
    }
}

/// Confere se a `Entrada` de um jogo está entre os arquivos do projeto
/// (caminhos relativos à pasta do projeto, com `/`).
pub fn check_entry(manifest: &Manifest, files: &[&str]) -> Option<Diagnostic> {
    let game = manifest.game.as_ref()?;
    let entry = game.entry.replace('\\', "/");
    if files.iter().any(|file| file.replace('\\', "/") == entry) {
        return None;
    }
    Some(
        Diagnostic::error(
            "projeto.missing-entry",
            format!(
                "O arquivo de entrada `{}` não existe na pasta do projeto",
                game.entry
            ),
            game.entry_span,
        )
        .with_help("Crie o arquivo ou aponte `Entrada` para um .fer que já exista."),
    )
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
        Err(error) => {
            diagnostics.push(Diagnostic::error(
                "projeto.invalid-name",
                error.to_string(),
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
    if manifest.kind != ProjectKind::Desktop {
        return None;
    }
    let start = manifest.start_window.as_str();
    let found = design_files.iter().any(|path| {
        let path = Path::new(path);
        path.extension()
            .is_some_and(|ext| ext == ferro_tela::FILE_EXTENSION)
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

/// Erro tipado nas operações de criação, validação e edição de projetos Ferro.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProjectError {
    #[error("O nome do projeto não pode ficar vazio")]
    EmptyProjectName,
    #[error("O nome do projeto pode ter no máximo {max} caracteres")]
    ProjectNameTooLong { max: usize },
    #[error("O nome do projeto não pode ter quebras de linha nem tabulações")]
    ProjectNameHasControlChars,
    #[error("O nome do projeto precisa ter ao menos uma letra ou um dígito")]
    ProjectNameNeedsAlphanumeric,
    #[error("Exemplo desconhecido: `{id}`. Exemplos: {available}.")]
    UnknownExample { id: String, available: String },
    #[error("A biblioteca não tem `{item}`.")]
    MissingLibraryAsset { item: String },
    #[error("manifesto inválido")]
    InvalidManifestStructure,
    #[error("modelo inválido: {message}")]
    InvalidTemplate { message: String },
    #[error("`{module}` não é um serviço que o projeto possa pedir. Serviços: {available}.")]
    UnknownPermission { module: String, available: String },
    #[error("Corrija os erros do .projeto antes de acrescentar a permissão.")]
    InvalidManifestForPermission,
    #[error("{0}")]
    ManifestEdit(String),
    #[error("O manifesto da biblioteca tem erro; corrija-o antes de adicionar recursos.")]
    InvalidLibraryManifest,
    #[error("O projeto não é uma biblioteca de recursos (Finalidade=\"Recursos\").")]
    NotResourceLibrary,
    #[error(
        "`{name}` não serve de nome de tela: use letras, dígitos e `_`, começando com letra (ex.: TelaPrincipal)."
    )]
    InvalidScreenName { name: String },
}

/// Regras do nome exibido do projeto.
pub fn validate_project_name(name: &str) -> Result<(), ProjectError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(ProjectError::EmptyProjectName);
    }
    if trimmed.chars().count() > MAX_NAME_CHARS {
        return Err(ProjectError::ProjectNameTooLong {
            max: MAX_NAME_CHARS,
        });
    }
    if trimmed.chars().any(char::is_control) {
        return Err(ProjectError::ProjectNameHasControlChars);
    }
    if file_stem(trimmed).is_empty() {
        return Err(ProjectError::ProjectNameNeedsAlphanumeric);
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

pub(crate) fn is_safe_project_path(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    !(normalized.is_empty()
        || normalized.starts_with('/')
        || normalized.as_bytes().get(1) == Some(&b':')
        || normalized.split('/').any(|part| part == ".."))
}

fn is_resource_path(path: &str) -> bool {
    is_safe_project_path(path)
}

/// Um arquivo do modelo, com caminho relativo à pasta do projeto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateFile {
    pub path: String,
    pub content: String,
}

/// Um arquivo binário do modelo, com caminho relativo à pasta do projeto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateAsset {
    pub path: String,
    pub content: &'static [u8],
}

/// Arquivos e pastas que o modelo *Aplicativo Desktop FERRO* cria.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    pub files: Vec<TemplateFile>,
    /// Arquivos binários (sprites e sons da biblioteca), com caminho relativo
    /// à pasta do projeto.
    pub assets: Vec<TemplateAsset>,
    pub directories: Vec<String>,
}

/// Projeto de exemplo que o aluno pode criar já pronto: um aplicativo (telas
/// e código) ou um jogo (o `principal.fer` e a janela).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExampleProject {
    pub id: &'static str,
    /// Nome sugerido para o projeto.
    pub name: &'static str,
    pub description: &'static str,
    /// Nível recomendado para começar a estudar este projeto de exemplo.
    pub difficulty: &'static str,
    pub kind: ProjectKind,
    /// Largura e altura da `<Janela>`, num jogo.
    pub window: (i32, i32),
    /// Arquivos da pasta do projeto, além do manifesto.
    pub files: &'static [(&'static str, &'static str)],
    /// Itens da biblioteca (`sprites/bola.png`) que o exemplo copia para
    /// `recursos/`.
    pub library: &'static [&'static str],
    /// O exemplo é um `.programa` com vários projetos: `files` traz o
    /// `.programa` e os `.projeto` prontos, cada projeto na sua pasta.
    pub programa: bool,
}

/// Exemplos de projeto desktop.
pub const EXAMPLE_PROJECTS: &[ExampleProject] = &[
    ExampleProject {
        id: "contador",
        name: "Contador",
        description: "Cria uma janela simples com um botão que aumenta um contador e um rótulo ligado a {dados.contagem}. Ao clicar, o valor muda e a tela acompanha a atualização; é uma introdução a eventos, dados da tela e vínculo entre interface e código.",
        difficulty: "Iniciante",
        kind: ProjectKind::Desktop,
        window: (0, 0),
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
        library: &[],
        programa: false,
    },
    ExampleProject {
        id: "editar-perfil",
        name: "Editar perfil",
        description: "Um aplicativo introdutório com duas telas. A edição recebe um registro Perfil; Salvar devolve o registro à janela principal, enquanto Cancelar fecha sem alterar o perfil.",
        difficulty: "Iniciante",
        kind: ProjectKind::Desktop,
        window: (0, 0),
        files: &[
            (
                "JanelaPrincipal.tela/JanelaPrincipal.design",
                include_str!(
                    "../assets/exemplos/editar-perfil/JanelaPrincipal.tela/JanelaPrincipal.design"
                ),
            ),
            (
                "JanelaPrincipal.tela/JanelaPrincipal.fer",
                include_str!(
                    "../assets/exemplos/editar-perfil/JanelaPrincipal.tela/JanelaPrincipal.fer"
                ),
            ),
            (
                "EditarPerfil.tela/EditarPerfil.design",
                include_str!(
                    "../assets/exemplos/editar-perfil/EditarPerfil.tela/EditarPerfil.design"
                ),
            ),
            (
                "EditarPerfil.tela/EditarPerfil.fer",
                include_str!("../assets/exemplos/editar-perfil/EditarPerfil.tela/EditarPerfil.fer"),
            ),
        ],
        library: &[],
        programa: false,
    },
    ExampleProject {
        id: "estudos",
        name: "Diário de Estudos",
        description: "Um aplicativo de estudos com três telas, abas, tabela, menus, seletores de data e hora e temporizador. O fluxo de cadastro também mostra como uma tela pode devolver dados para outra, reunindo navegação e componentes de interface em um projeto maior.",
        difficulty: "Avançado",
        kind: ProjectKind::Desktop,
        window: (0, 0),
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
        library: &[],
        programa: false,
    },
    ExampleProject {
        id: "coletor-de-estrelas",
        name: "Coletor de Estrelas",
        description: "Pilote uma nave, colete estrelas de valores diferentes e desvie dos asteroides. O programa separa o jogo, as regras e a parte visual em projetos distintos, com desenho e sons; é um exemplo avançado de organização de um jogo completo.",
        difficulty: "Avançado",
        kind: ProjectKind::Game,
        window: (640, 480),
        files: &[
            (
                "coletor-de-estrelas.programa",
                include_str!("../assets/exemplos/jogos/coletor/coletor-de-estrelas.programa"),
            ),
            (
                "Jogo/jogo.projeto",
                include_str!("../assets/exemplos/jogos/coletor/Jogo/jogo.projeto"),
            ),
            (
                "Jogo/principal.fer",
                include_str!("../assets/exemplos/jogos/coletor/Jogo/principal.fer"),
            ),
            (
                "Jogo/Fase1.cena",
                include_str!("../assets/exemplos/jogos/coletor/Jogo/Fase1.cena"),
            ),
            (
                "Regras/regras.projeto",
                include_str!("../assets/exemplos/jogos/coletor/Regras/regras.projeto"),
            ),
            (
                "Regras/regras.fer",
                include_str!("../assets/exemplos/jogos/coletor/Regras/regras.fer"),
            ),
            (
                "Visual/visual.projeto",
                include_str!("../assets/exemplos/jogos/coletor/Visual/visual.projeto"),
            ),
            (
                "Visual/visual.fer",
                include_str!("../assets/exemplos/jogos/coletor/Visual/visual.fer"),
            ),
        ],
        library: &[],
        programa: true,
    },
    ExampleProject {
        id: "animacao-por-quadros",
        name: "Animação por Quadros",
        description: "Veja uma sequência de quatro imagens avançar com duração fixa; espaço pausa, Enter reinicia e o estado não depende do relógio interno de GIF.",
        difficulty: "Iniciante",
        kind: ProjectKind::Game,
        window: (480, 320),
        files: &[(
            DEFAULT_GAME_ENTRY,
            include_str!("../assets/exemplos/jogos/animacao_por_quadros.fer"),
        )],
        library: &[
            "sprites/quadro_01.png",
            "sprites/quadro_02.png",
            "sprites/quadro_03.png",
            "sprites/quadro_04.png",
        ],
        programa: false,
    },
    ExampleProject {
        id: "chuva-de-meteoros",
        name: "Chuva de Meteoros",
        description: "Desvie dos meteoros enquanto a velocidade aumenta e as vidas diminuem ao ser atingido. O jogo usa vetores paralelos para manter os objetos em movimento e atualizar a dificuldade ao longo da partida.",
        difficulty: "Intermediário",
        kind: ProjectKind::Game,
        window: (480, 640),
        files: &[(
            DEFAULT_GAME_ENTRY,
            include_str!("../assets/exemplos/jogos/chuva_de_meteoros.fer"),
        )],
        library: &[],
        programa: false,
    },
    ExampleProject {
        id: "minhoca",
        name: "Minhoca",
        description: "Guie a minhoca pela grade para comer frutas e crescer sem colidir com o próprio corpo. O exemplo combina vetores dinâmicos, direção representada por enum e regras de movimento em uma atualização contínua.",
        difficulty: "Avançado",
        kind: ProjectKind::Game,
        window: (600, 470),
        files: &[(
            DEFAULT_GAME_ENTRY,
            include_str!("../assets/exemplos/jogos/minhoca.fer"),
        )],
        library: &[],
        programa: false,
    },
    ExampleProject {
        id: "quebra-tijolos",
        name: "Quebra-tijolos",
        description: "Rebata a bola para destruir os tijolos e acompanhe colisões, vidas, imagens e efeitos sonoros. O projeto inclui recursos em pastas próprias e mostra como combiná-los com regras de jogo e desenho da janela.",
        difficulty: "Avançado",
        kind: ProjectKind::Game,
        window: (480, 560),
        files: &[(
            DEFAULT_GAME_ENTRY,
            include_str!("../assets/exemplos/jogos/quebra_tijolos.fer"),
        )],
        library: &[
            "sprites/raquete.png",
            "sprites/bola.png",
            "sprites/tijolo.png",
            "sprites/coracao.png",
            "sons/bipe.wav",
            "sons/moeda.wav",
            "sons/dano.wav",
            "sons/fim_de_jogo.wav",
            "sons/vitoria.wav",
        ],
        programa: false,
    },
];

/// Modelo de um projeto de exemplo, com o nome escolhido no manifesto.
pub fn example_template(id: &str, name: &str) -> Result<Template, ProjectError> {
    validate_project_name(name)?;
    let example = EXAMPLE_PROJECTS
        .iter()
        .find(|example| example.id == id)
        .ok_or_else(|| {
            let ids: Vec<_> = EXAMPLE_PROJECTS.iter().map(|e| e.id).collect();
            ProjectError::UnknownExample {
                id: id.to_owned(),
                available: ids.join(", "),
            }
        })?;
    let name = name.trim();
    if example.programa {
        return Ok(programa_example_template(example));
    }
    let manifest = match example.kind {
        ProjectKind::Desktop => format!(
            "<Projeto Nome=\"{}\" Versao=\"0.1.0\" JanelaInicial=\"{DEFAULT_WINDOW}\" />\n",
            escape(name, false)
        ),
        ProjectKind::Game => format!(
            "<Projeto Tipo=\"Jogo\" Nome=\"{name}\" Versao=\"0.1.0\" Entrada=\"{DEFAULT_GAME_ENTRY}\" Formato=\"1\">\n\
             <Janela Titulo=\"{name}\" Largura=\"{}\" Altura=\"{}\" Fps=\"60\" />\n\
             </Projeto>\n",
            example.window.0,
            example.window.1,
            name = escape(name, false),
        ),
        ProjectKind::Library => format!(
            "<Projeto Tipo=\"Biblioteca\" Nome=\"{name}\" Versao=\"0.1.0\" Finalidade=\"Recursos\" />\n",
            name = escape(name, false),
        ),
        ProjectKind::Console => format!(
            "<Projeto Tipo=\"Console\" Nome=\"{name}\" Versao=\"0.1.0\" Entrada=\"principal.fer\" />\n",
            name = escape(name, false),
        ),
    };
    let mut files = vec![TemplateFile {
        path: format!("{}.{MANIFEST_EXTENSION}", file_stem(name)),
        content: ferro_tela::format_source(&manifest).unwrap_or(manifest),
    }];
    files.extend(example.files.iter().map(|(path, content)| TemplateFile {
        path: (*path).to_owned(),
        content: (*content).to_owned(),
    }));
    // A pasta de recursos (num jogo, com sprites, sons e fontes) e a pasta de
    // cada tela do exemplo.
    let mut directories = vec![RESOURCES_DIR.to_owned()];
    if example.kind == ProjectKind::Game {
        directories.extend(GAME_RESOURCE_DIRS.iter().map(|dir| (*dir).to_owned()));
    }
    for (path, _) in example.files {
        if let Some((folder, _)) = path.rsplit_once('/')
            && !directories.iter().any(|d| d == folder)
        {
            directories.push(folder.to_owned());
        }
    }
    let assets = example
        .library
        .iter()
        .map(|item| {
            crate::biblioteca::file(item)
                .map(|content| TemplateAsset {
                    path: format!("{RESOURCES_DIR}/{item}"),
                    content,
                })
                .ok_or_else(|| ProjectError::MissingLibraryAsset {
                    item: (*item).to_owned(),
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Template {
        files,
        assets,
        directories,
    })
}

/// Monta o modelo *Aplicativo Desktop FERRO* para um projeto com este nome.
///
/// O modelo cria o manifesto, a pasta de recursos e a tela inicial na pasta
/// `JanelaPrincipal.tela`, com o desenho e o código (ADR 0018, Emenda 6).
pub fn desktop_template(name: &str) -> Result<Template, ProjectError> {
    validate_project_name(name)?;
    let name = name.trim();
    let manifest = format!(
        "<Projeto Nome=\"{}\" Versao=\"0.1.0\" JanelaInicial=\"{DEFAULT_WINDOW}\" />\n",
        escape(name, false)
    );
    let canonical = |source: String| {
        ferro_tela::format_source(&source)
            .map_err(|d| ProjectError::InvalidTemplate { message: d.message })
    };
    let mut files = vec![TemplateFile {
        path: format!("{}.{MANIFEST_EXTENSION}", file_stem(name)),
        content: canonical(manifest)?,
    }];
    files.extend(screen_template(DEFAULT_WINDOW, name)?);
    Ok(Template {
        files,
        assets: Vec::new(),
        directories: vec![
            RESOURCES_DIR.to_owned(),
            screen_folder(DEFAULT_WINDOW).to_owned(),
        ],
    })
}

/// O que o diálogo "Novo projeto" pede para um aplicativo com janelas ou um
/// jogo: como no Visual Studio, o nome do programa (a solução) e o do projeto
/// de partida, e as bibliotecas opcionais.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramaSpec {
    /// Nome do programa: o `.programa` e a pasta que o contém.
    pub programa_name: String,
    /// Nome do projeto de partida (pode ter espaços e acentos).
    pub project_name: String,
    /// Jogo 2D (`true`) ou aplicativo com janelas.
    pub game: bool,
    /// Aplicativo de console (CLI elaborada); vale mais que `game`.
    pub console: bool,
    /// Biblioteca de lógica `Regras`.
    pub logic: bool,
    /// Biblioteca de recursos `Sprites`.
    pub resources: bool,
}

/// Chave (e pasta) do projeto a partir do nome que a pessoa digitou:
/// identificador ASCII sem acentos, palavras emendadas (`Pega Moedas` →
/// `PegaMoedas`). Não repete as bibliotecas do modelo nem os namespaces
/// embutidos.
pub fn project_key(name: &str) -> String {
    let plain: String = name
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'A',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'É' | 'È' | 'Ê' | 'Ë' => 'E',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'O',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
            'ç' => 'c',
            'Ç' => 'C',
            'ñ' => 'n',
            'Ñ' => 'N',
            other => other,
        })
        .collect();
    let mut key = String::new();
    for word in plain.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            key.push(first.to_ascii_uppercase());
            key.extend(chars);
        }
    }
    if key.is_empty() {
        key = "App".to_owned();
    }
    if key.starts_with(|c: char| c.is_ascii_digit()) {
        key.insert(0, 'P');
    }
    const TAKEN: &[&str] = &[
        "Regras",
        "Sprites",
        "Matematica",
        "Texto",
        "Util",
        "Tipos",
        "Calendario",
        "Arquivos",
        "Json",
        "Internet",
        "Graficos",
        "Teclado",
        "Mouse",
        "Sons",
        "Telas",
        "Opcao",
        "Resultado",
    ];
    if TAKEN.contains(&key.as_str()) {
        key.push_str("App");
    }
    key
}

/// Insere `<Referencia Projeto="..." />` em cada chave de `references`.
fn with_references(manifest: &str, references: &[&str]) -> Result<String, ProjectError> {
    if references.is_empty() {
        return Ok(manifest.to_owned());
    }
    let refs: String = references
        .iter()
        .map(|key| format!("<Referencia Projeto=\"{key}\" />\n"))
        .collect();
    let trimmed = manifest.trim_end();
    let source = if let Some(open) = trimmed.strip_suffix("/>") {
        format!("{}>\n{refs}</Projeto>\n", open.trim_end())
    } else if let Some(body) = trimmed.strip_suffix("</Projeto>") {
        // As referências vêm antes do resto (como a <Janela>).
        let close = body
            .find('>')
            .ok_or(ProjectError::InvalidManifestStructure)?;
        format!(
            "{}\n{refs}{}</Projeto>\n",
            &body[..=close],
            &body[close + 1..]
        )
    } else {
        return Err(ProjectError::InvalidManifestStructure);
    };
    ferro_tela::format_source(&source)
        .map_err(|d| ProjectError::InvalidTemplate { message: d.message })
}

/// Monta o programa do diálogo "Novo projeto": o `.programa`, o projeto de
/// partida na pasta da chave dele e as bibliotecas escolhidas. Devolve o
/// modelo e o arquivo a abrir em seguida.
pub fn programa_template(spec: &ProgramaSpec) -> Result<(Template, String), ProjectError> {
    validate_project_name(&spec.programa_name)?;
    validate_project_name(&spec.project_name)?;
    let programa_name = spec.programa_name.trim();
    let project_name = spec.project_name.trim();
    let key = project_key(project_name);
    let format = |source: String| {
        ferro_tela::format_source(&source)
            .map_err(|d| ProjectError::InvalidTemplate { message: d.message })
    };
    let mut libraries: Vec<&str> = Vec::new();
    if spec.logic {
        libraries.push("Regras");
    }
    if spec.resources {
        libraries.push("Sprites");
    }

    let mut files = Vec::new();
    let mut assets = Vec::new();
    let mut directories = vec![key.clone()];

    // O projeto de partida.
    let open_path = if spec.console {
        let manifest = format(format!(
            "<Projeto Tipo=\"Console\" Nome=\"{name}\" Versao=\"0.1.0\" Entrada=\"{CONSOLE_ENTRY}\" Formato=\"1\" />\n",
            name = escape(project_name, false),
        ))?;
        files.push(TemplateFile {
            path: format!("{key}/{}.{MANIFEST_EXTENSION}", file_stem(project_name)),
            content: with_references(&manifest, &libraries)?,
        });
        files.push(TemplateFile {
            path: format!("{key}/{CONSOLE_ENTRY}"),
            content: if spec.logic {
                CONSOLE_RULES_TEMPLATE.to_owned()
            } else {
                CONSOLE_TEMPLATE.to_owned()
            },
        });
        format!("{key}/{CONSOLE_ENTRY}")
    } else if spec.game {
        // O modelo completo usa as duas bibliotecas; sem elas, o ciclo simples.
        let full = spec.logic && spec.resources;
        let manifest = format(format!(
            "<Projeto Tipo=\"Jogo\" Nome=\"{name}\" Versao=\"0.1.0\" Entrada=\"{DEFAULT_GAME_ENTRY}\" Formato=\"1\">\n\
             <Janela Titulo=\"{name}\" Largura=\"800\" Altura=\"600\" Fps=\"60\" />\n\
             </Projeto>\n",
            name = escape(project_name, false),
        ))?;
        files.push(TemplateFile {
            path: format!("{key}/{}.{MANIFEST_EXTENSION}", file_stem(project_name)),
            content: with_references(&manifest, &libraries)?,
        });
        files.push(TemplateFile {
            path: format!("{key}/{DEFAULT_GAME_ENTRY}"),
            content: if full {
                GAME_ENTRY_TEMPLATE.to_owned()
            } else {
                GAME_SIMPLE_TEMPLATE.to_owned()
            },
        });
        directories.push(format!("{key}/{RESOURCES_DIR}"));
        directories.extend(GAME_RESOURCE_DIRS.iter().map(|dir| format!("{key}/{dir}")));
        format!("{key}/{DEFAULT_GAME_ENTRY}")
    } else {
        let app = desktop_template(project_name)?;
        for file in app.files {
            let content = if file.path.ends_with(&format!(".{MANIFEST_EXTENSION}")) {
                with_references(&file.content, &libraries)?
            } else {
                file.content
            };
            files.push(TemplateFile {
                path: format!("{key}/{}", file.path),
                content,
            });
        }
        directories.extend(app.directories.iter().map(|dir| format!("{key}/{dir}")));
        format!(
            "{key}/{}/{DEFAULT_WINDOW}.{}",
            screen_folder(DEFAULT_WINDOW),
            ferro_tela::FILE_EXTENSION
        )
    };

    // As bibliotecas.
    if spec.logic {
        directories.push("Regras".into());
        files.push(TemplateFile {
            path: format!("Regras/regras.{MANIFEST_EXTENSION}"),
            content: format(
                "<Projeto Nome=\"Regras\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" Versao=\"0.1.0\" Formato=\"1\" />\n"
                    .to_owned(),
            )?,
        });
        files.push(TemplateFile {
            path: "Regras/regras.fer".into(),
            content: if spec.game && !spec.console {
                GAME_RULES_TEMPLATE.to_owned()
            } else {
                LOGIC_LIBRARY_TEMPLATE.to_owned()
            },
        });
    }
    if spec.resources {
        directories.push("Sprites".into());
        directories.push(format!("Sprites/{RESOURCES_DIR}"));
        directories.extend(
            GAME_RESOURCE_DIRS
                .iter()
                .map(|dir| format!("Sprites/{dir}")),
        );
        let mut sprites = String::from(
            "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\" Versao=\"0.1.0\" Formato=\"1\">\n",
        );
        // Um jogo já começa com a nave, a moeda e o som; um aplicativo começa vazio.
        if spec.game {
            for (constant, library, kind) in GAME_TEMPLATE_RESOURCES {
                let path = format!("{RESOURCES_DIR}/{library}");
                sprites.push_str(&format!(
                    "<Recurso Nome=\"{constant}\" Arquivo=\"{path}\" Tipo=\"{kind}\" />\n"
                ));
                let content = crate::biblioteca::file(library).ok_or_else(|| {
                    ProjectError::MissingLibraryAsset {
                        item: (*library).to_owned(),
                    }
                })?;
                assets.push(TemplateAsset {
                    path: format!("Sprites/{path}"),
                    content,
                });
            }
        }
        sprites.push_str("</Projeto>\n");
        files.push(TemplateFile {
            path: format!("Sprites/sprites.{MANIFEST_EXTENSION}"),
            content: format(sprites)?,
        });
    }

    // O programa, com o projeto de partida e as bibliotecas.
    let mut projects = format!("<Projeto Nome=\"{key}\" Caminho=\"{}\" />\n", files[0].path);
    if spec.logic {
        projects.push_str(&format!(
            "<Projeto Nome=\"Regras\" Caminho=\"Regras/regras.{MANIFEST_EXTENSION}\" />\n"
        ));
    }
    if spec.resources {
        projects.push_str(&format!(
            "<Projeto Nome=\"Sprites\" Caminho=\"Sprites/sprites.{MANIFEST_EXTENSION}\" />\n"
        ));
    }
    let programa = format(format!(
        "<Programa Nome=\"{}\" Formato=\"1\" ProjetoInicial=\"{key}\">\n{projects}</Programa>\n",
        escape(programa_name, false)
    ))?;
    files.insert(
        0,
        TemplateFile {
            path: format!("{}.programa", file_stem(programa_name)),
            content: programa,
        },
    );
    Ok((
        Template {
            files,
            assets,
            directories,
        },
        open_path,
    ))
}

/// O ciclo de jogo sem bibliotecas, para um jogo criado sem Regras e Sprites.
const GAME_SIMPLE_TEMPLATE: &str = include_str!("../assets/modelos/jogo/simples.fer");
/// A biblioteca de lógica de um aplicativo novo.
/// A entrada de um aplicativo de console.
pub const CONSOLE_ENTRY: &str = "principal.fer";

const CONSOLE_TEMPLATE: &str = "// Aplicativo de console: roda no terminal, lendo e escrevendo texto.\n\nfuncao inicio() {\n    escreva(\"Como você se chama? \");\n    seja mutavel nome: cadeia = \"\";\n    leia(nome);\n    escreva(\"Olá, \", nome, \"!\\n\");\n}\n";

const CONSOLE_RULES_TEMPLATE: &str = "// Aplicativo de console: lê e escreve no terminal; as contas ficam na\n// biblioteca Regras, chamada pelo nome do projeto.\n\nfuncao inicio() {\n    escreva(\"Digite um número: \");\n    seja mutavel numero: inteiro = 0;\n    leia(numero);\n    escreva(\"O dobro é \", Regras.dobro(numero), \"\\n\");\n}\n";

const LOGIC_LIBRARY_TEMPLATE: &str = "// Regras do programa: funções de lógica, sem telas nem entrada.\n// Outros projetos as chamam pelo nome do projeto: Regras.dobro(21).\n\nfuncao dobro(numero: inteiro) -> inteiro {\n    retorne numero * 2;\n}\n";

/// Um exemplo `.programa`: os arquivos como estão, com as pastas de cada
/// projeto criadas antes (as de cima primeiro).
fn programa_example_template(example: &ExampleProject) -> Template {
    let mut directories: Vec<String> = Vec::new();
    for (path, _) in example.files {
        let mut folder = String::new();
        for part in path
            .split('/')
            .collect::<Vec<_>>()
            .iter()
            .rev()
            .skip(1)
            .rev()
        {
            if !folder.is_empty() {
                folder.push('/');
            }
            folder.push_str(part);
            if !directories.contains(&folder) {
                directories.push(folder.clone());
            }
        }
    }
    Template {
        files: example
            .files
            .iter()
            .map(|(path, content)| TemplateFile {
                path: (*path).to_owned(),
                content: (*content).to_owned(),
            })
            .collect(),
        assets: Vec::new(),
        directories,
    }
}

/// O arquivo a abrir depois de criar o exemplo: a entrada do jogo (no
/// projeto Jogo, num `.programa`) ou a primeira tela.
pub fn example_open_path(example: &ExampleProject) -> Option<&'static str> {
    if example.kind != ProjectKind::Game {
        return None;
    }
    Some(if example.programa {
        "Jogo/principal.fer"
    } else {
        DEFAULT_GAME_ENTRY
    })
}

/// Monta o modelo *Jogo 2D FERRO* (ADR 0022): um `.programa` com três
/// projetos, como num jogo de verdade.
///
/// - `Jogo/`: o projeto de partida, com a `<Janela>` e o ciclo iniciar /
///   atualizar / desenhar; só lê a entrada e desenha;
/// - `Regras/`: biblioteca de lógica, com as regras como funções puras;
/// - `Sprites/`: biblioteca de recursos, com imagens e sons da biblioteca do
///   Ferro Studio por constantes (`Sprites.nave`).
pub fn game_template(name: &str) -> Result<Template, ProjectError> {
    validate_project_name(name)?;
    let name = escape(name.trim(), false);
    let format = |source: String| {
        ferro_tela::format_source(&source)
            .map_err(|d| ProjectError::InvalidTemplate { message: d.message })
    };
    let programa = format(format!(
        "<Programa Nome=\"{name}\" Formato=\"1\" ProjetoInicial=\"Jogo\">\n\
         <Projeto Nome=\"Jogo\" Caminho=\"Jogo/jogo.{MANIFEST_EXTENSION}\" />\n\
         <Projeto Nome=\"Regras\" Caminho=\"Regras/regras.{MANIFEST_EXTENSION}\" />\n\
         <Projeto Nome=\"Sprites\" Caminho=\"Sprites/sprites.{MANIFEST_EXTENSION}\" />\n\
         </Programa>\n"
    ))?;
    let jogo = format(format!(
        "<Projeto Tipo=\"Jogo\" Nome=\"{name}\" Versao=\"0.1.0\" Entrada=\"{DEFAULT_GAME_ENTRY}\" Formato=\"1\">\n\
         <Referencia Projeto=\"Regras\" />\n\
         <Referencia Projeto=\"Sprites\" />\n\
         <Janela Titulo=\"{name}\" Largura=\"800\" Altura=\"600\" Fps=\"60\" />\n\
         </Projeto>\n"
    ))?;
    let regras = format(
        "<Projeto Nome=\"Regras\" Tipo=\"Biblioteca\" Finalidade=\"Logica\" Versao=\"0.1.0\" Formato=\"1\" />\n"
            .to_owned(),
    )?;
    let mut sprites = String::from(
        "<Projeto Nome=\"Sprites\" Tipo=\"Biblioteca\" Finalidade=\"Recursos\" Versao=\"0.1.0\" Formato=\"1\">\n",
    );
    let mut assets = Vec::new();
    for (constant, library, kind) in GAME_TEMPLATE_RESOURCES {
        let path = format!("{RESOURCES_DIR}/{library}");
        sprites.push_str(&format!(
            "<Recurso Nome=\"{constant}\" Arquivo=\"{path}\" Tipo=\"{kind}\" />\n"
        ));
        let content =
            crate::biblioteca::file(library).ok_or_else(|| ProjectError::MissingLibraryAsset {
                item: (*library).to_owned(),
            })?;
        assets.push(TemplateAsset {
            path: format!("Sprites/{path}"),
            content,
        });
    }
    sprites.push_str("</Projeto>\n");
    let sprites = format(sprites)?;
    let file = |path: &str, content: String| TemplateFile {
        path: path.to_owned(),
        content,
    };
    let mut directories = vec!["Jogo".to_owned(), "Regras".to_owned(), "Sprites".to_owned()];
    directories.push(format!("Sprites/{RESOURCES_DIR}"));
    directories.extend(
        GAME_RESOURCE_DIRS
            .iter()
            .map(|dir| format!("Sprites/{dir}")),
    );
    Ok(Template {
        files: vec![
            file(&format!("{}.programa", file_stem(&name)), programa),
            file(&format!("Jogo/jogo.{MANIFEST_EXTENSION}"), jogo),
            file(
                &format!("Jogo/{DEFAULT_GAME_ENTRY}"),
                GAME_ENTRY_TEMPLATE.to_owned(),
            ),
            file(&format!("Regras/regras.{MANIFEST_EXTENSION}"), regras),
            file("Regras/regras.fer", GAME_RULES_TEMPLATE.to_owned()),
            file(&format!("Sprites/sprites.{MANIFEST_EXTENSION}"), sprites),
        ],
        assets,
        directories,
    })
}

/// Recursos do modelo de jogo: constante, item da biblioteca e tipo.
const GAME_TEMPLATE_RESOURCES: &[(&str, &str, &str)] = &[
    ("nave", "sprites/nave_azul.png", "Imagem"),
    ("moeda", "sprites/moeda.png", "Imagem"),
    ("som_moeda", "sons/moeda.wav", "Som"),
];

/// O `principal.fer` do projeto Jogo do modelo.
const GAME_ENTRY_TEMPLATE: &str = include_str!("../assets/modelos/jogo/Jogo/principal.fer");
/// As regras do projeto Regras do modelo.
const GAME_RULES_TEMPLATE: &str = include_str!("../assets/modelos/jogo/Regras/regras.fer");

/// Um arquivo a cadastrar numa biblioteca de recursos: o caminho dentro do
/// projeto (`recursos/sprites/nave.png`), o tipo e o nome sugerido para a
/// constante.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewResource {
    pub path: String,
    pub kind: ResourceKind,
    pub name_hint: String,
}

/// Nome de constante a partir do nome de um arquivo: minúsculas, sem acentos,
/// letras, dígitos e `_`, começando por letra (`Nave Azul.png` → `nave_azul`).
pub fn resource_constant_name(hint: &str) -> String {
    let stem = hint.rsplit(['/', '\\']).next().unwrap_or(hint);
    let stem = stem.split('.').next().unwrap_or(stem);
    let mut name = String::new();
    for c in project_key(stem).chars() {
        if c.is_ascii_uppercase() {
            if !name.is_empty() && !name.ends_with('_') {
                name.push('_');
            }
            name.push(c.to_ascii_lowercase());
        } else {
            name.push(c);
        }
    }
    let name = name.trim_matches('_').to_owned();
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
        format!("recurso_{name}")
    } else {
        name
    }
}

/// O manifesto de uma biblioteca de recursos com um `<Recurso>` para cada
/// arquivo de `items` que ainda não está cadastrado. Devolve o manifesto e o
/// nome da constante de cada item, na ordem (o já existente, para quem já
/// estava cadastrado).
pub fn add_resources(
    manifest_source: &str,
    items: &[NewResource],
) -> Result<(String, Vec<String>), ProjectError> {
    let analysis = analyze_manifest(manifest_source);
    let manifest = analysis
        .manifest
        .ok_or(ProjectError::InvalidLibraryManifest)?;
    if manifest.purpose != Some(Purpose::Resources) {
        return Err(ProjectError::NotResourceLibrary);
    }
    let mut taken: Vec<String> = manifest.resources.iter().map(|r| r.name.clone()).collect();
    let mut lines = String::new();
    let mut names = Vec::new();
    for item in items {
        if let Some(existing) = manifest.resources.iter().find(|r| r.path == item.path) {
            names.push(existing.name.clone());
            continue;
        }
        let base = resource_constant_name(&item.name_hint);
        let mut name = base.clone();
        let mut n = 2;
        while taken.contains(&name) {
            name = format!("{base}_{n}");
            n += 1;
        }
        taken.push(name.clone());
        let kind = match item.kind {
            ResourceKind::Image => "Imagem",
            ResourceKind::Sound => "Som",
        };
        lines.push_str(&format!(
            "<Recurso Nome=\"{name}\" Arquivo=\"{}\" Tipo=\"{kind}\" />\n",
            escape(&item.path, false)
        ));
        names.push(name);
    }
    if lines.is_empty() {
        return Ok((manifest_source.to_owned(), names));
    }
    let trimmed = manifest_source.trim_end();
    let source = if let Some(open) = trimmed.strip_suffix("/>") {
        format!("{}>\n{lines}</Projeto>\n", open.trim_end())
    } else if let Some(close) = trimmed.rfind("</Projeto") {
        format!("{}{lines}{}\n", &trimmed[..close], &trimmed[close..])
    } else {
        return Err(ProjectError::ManifestEdit(
            "Não foi possível editar o manifesto da biblioteca.".into(),
        ));
    };
    let formatted = ferro_tela::format_source(&source)
        .map_err(|d| ProjectError::ManifestEdit(format!("manifesto inválido: {}", d.message)))?;
    Ok((formatted, names))
}

/// O `.projeto` com `module` acrescentado em `Permissoes`, no fim da lista.
/// Sem mudança se o serviço já está lá; erro se o serviço não existe ou se o
/// manifesto tem erro de sintaxe.
pub fn add_permission(manifest_source: &str, module: &str) -> Result<String, ProjectError> {
    if !PERMISSIONS.contains(&module) {
        return Err(ProjectError::UnknownPermission {
            module: module.to_owned(),
            available: PERMISSIONS.join(", "),
        });
    }
    let analysis = analyze_manifest(manifest_source);
    let Some(manifest) = analysis.manifest else {
        return Err(ProjectError::InvalidManifestForPermission);
    };
    if manifest.permissions.iter().any(|p| p == module) {
        return Ok(manifest_source.to_owned());
    }
    let mut permissions = manifest.permissions;
    permissions.push(module.to_owned());
    ferro_tela::edit::edit_source(
        manifest_source,
        &[ferro_tela::edit::Edit::SetAttribute {
            path: Vec::new(),
            name: "Permissoes".into(),
            value: permissions.join(","),
        }],
    )
    .map_err(|error| ProjectError::ManifestEdit(error.to_string()))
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
pub fn screen_template(name: &str, title: &str) -> Result<Vec<TemplateFile>, ProjectError> {
    validate_screen_name(name)?;
    let design = format!(
        "<Janela Nome=\"{name}\" Titulo=\"{}\" Largura=\"400\" Altura=\"300\">\n\
         <!-- Arraste controles da caixa de ferramentas para a janela. -->\n\
         <Rotulo Nome=\"lblBoasVindas\" X=\"16\" Y=\"16\" Texto=\"Olá! Esta é a sua primeira tela.\" />\n\
         </Janela>\n",
        escape(title, true)
    );
    let design = ferro_tela::format_source(&design)
        .map_err(|d| ProjectError::InvalidTemplate { message: d.message })?;
    let folder = screen_folder(name);
    Ok(vec![
        TemplateFile {
            path: format!("{folder}/{name}.{}", ferro_tela::FILE_EXTENSION),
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
pub fn validate_screen_name(name: &str) -> Result<(), ProjectError> {
    let mut chars = name.chars();
    let starts = chars.next().is_some_and(char::is_alphabetic);
    if !starts || !chars.all(|c| c.is_alphanumeric() || c == '_') {
        return Err(ProjectError::InvalidScreenName {
            name: name.to_owned(),
        });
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
    let design = folder.join(format!("{name}.{}", ferro_tela::FILE_EXTENSION));
    if design.is_file() {
        return Some(ScreenFiles {
            name: name.to_owned(),
            design,
            code: folder.join(format!("{name}.fer")),
        });
    }
    let design = project.join(format!("{name}.{}", ferro_tela::FILE_EXTENSION));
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
            } else if path.extension()? == ferro_tela::FILE_EXTENSION {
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
