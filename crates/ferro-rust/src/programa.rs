//! Exportação de um programa Ferro como um workspace Cargo, sem executar Cargo.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

use ferro_frontend::{LowerOptions, Namespace, NamespaceConstant, declared_functions};
use ferro_hir::{Diagnostic, ResourceKind, ResourceRef, Type};
use ferro_projeto::project::{GameWindow, ProjectKind, Purpose};
use ferro_tela::value::is_identifier;

#[derive(Debug)]
pub struct ProgramaCrate {
    pub key: String,
    pub package_name: String,
    pub kind: ProjectKind,
    pub purpose: Option<Purpose>,
    /// `(nome, design, código)`.
    pub screens: Vec<(String, String, String)>,
    /// `(caminho relativo à pasta do projeto, código)`.
    pub sources: Vec<(String, String)>,
    pub references: Vec<String>,
    /// `(nome, caminho relativo à raiz do programa, tipo)`.
    pub resources: Vec<(String, String, ResourceKind)>,
    pub initial_window: Option<String>,
    pub game_window: Option<GameWindow>,
}

#[derive(Debug, serde::Serialize)]
pub struct ExportedPrograma {
    pub files: Vec<(String, String)>,
    pub assets: Vec<(String, Vec<u8>)>,
}

pub fn rust_run_unavailable_message(kind: ProjectKind) -> Option<&'static str> {
    (kind == ProjectKind::Game).then_some(
        "Executar como Rust não está disponível para jogos: falta a exportação Macroquad (Fase 2 do ADR 0022).",
    )
}

pub fn export_library_rs(sources: &[&str]) -> Result<String, Vec<Diagnostic>> {
    export_library_with_namespaces(sources, &[])
}

fn export_library_with_namespaces(
    sources: &[&str],
    namespaces: &[Namespace],
) -> Result<String, Vec<Diagnostic>> {
    // Juntar com uma quebra de linha permite resolver funções e tipos entre
    // arquivos sem fazer um comentário de linha avançar para a próxima fonte.
    let source = sources.join("\n");
    let options = LowerOptions {
        require_entry: false,
        namespaces: namespaces.to_vec(),
        ..LowerOptions::default()
    };
    let program = crate::lower_for_export(&source, &options, &[])?;
    Ok(format!(
        "#![allow(dead_code, non_camel_case_types, non_snake_case, unused)]\n{}",
        crate::codegen::render_library(&program)
    ))
}

/// O `main.rs` de um aplicativo de console: o `inicio` do projeto, chamando
/// as bibliotecas pelos crates do workspace.
fn export_console_main(
    sources: &[&str],
    namespaces: &[Namespace],
) -> Result<String, Vec<Diagnostic>> {
    let source = sources.join("\n");
    let options = LowerOptions {
        require_entry: true,
        namespaces: namespaces.to_vec(),
        ..LowerOptions::default()
    };
    let program = crate::lower_for_export(&source, &options, &[])?;
    Ok(crate::codegen::render_ferro_with_map(&program).code)
}

/// Por padrão, imagens de tela são relativas à pasta com a chave do crate.
pub fn export_programa_cargo(
    root: &Path,
    crates: &[ProgramaCrate],
    initial: &str,
) -> Result<ExportedPrograma, String> {
    export_programa_cargo_with_project_dirs(root, crates, initial, &BTreeMap::new())
}

/// Como [`export_programa_cargo`], com as pastas de origem dos projetos
/// relativas à raiz. A pasta exportada continua sendo a chave do projeto.
pub fn export_programa_cargo_with_project_dirs(
    root: &Path,
    crates: &[ProgramaCrate],
    initial: &str,
    project_dirs: &BTreeMap<String, PathBuf>,
) -> Result<ExportedPrograma, String> {
    let root = fs::canonicalize(root).map_err(|err| format!("Raiz do programa inválida: {err}"))?;
    let mut keys = BTreeSet::new();
    let mut packages = BTreeMap::new();
    let mut package_names = BTreeSet::new();
    for project in crates {
        if !is_identifier(&project.key) || !keys.insert(project.key.to_ascii_lowercase()) {
            return Err(format!(
                "Chave de projeto Cargo inválida ou duplicada: `{}`.",
                project.key
            ));
        }
        let name = crate::cargo_package_name(&project.package_name);
        if !package_names.insert(name.clone()) {
            return Err(format!("Nome de pacote Cargo duplicado: `{name}`."));
        }
        packages.insert(project.key.as_str(), name);
    }
    if !crates
        .iter()
        .any(|p| p.key == initial && p.kind != ProjectKind::Library)
    {
        return Err(format!(
            "Projeto inicial inválido para o workspace Cargo: `{initial}`."
        ));
    }

    let members = crates
        .iter()
        .map(|p| format!("\"{}\"", p.key))
        .collect::<Vec<_>>();
    let mut output = ExportedPrograma {
        files: vec![(
            "Cargo.toml".into(),
            format!(
                "[workspace]\nmembers = [{}]\ndefault-members = [\"{initial}\"]\nresolver = \"2\"\n",
                members.join(", ")
            ),
        )],
        assets: Vec::new(),
    };
    for project in crates {
        let key = &project.key;
        for reference in &project.references {
            if !packages.contains_key(reference.as_str()) {
                return Err(format!(
                    "O projeto `{key}` referencia `{reference}`, que não existe."
                ));
            }
        }
        // As descrições do serviço são fornecidas na ordem do grafo.
        let dependencies = crates
            .iter()
            .filter(|p| project.references.contains(&p.key));
        let mut path_dependencies = String::new();
        let mut namespaces = Vec::new();
        for target in dependencies {
            let alias = dependency_alias(&target.key);
            let name = &packages[target.key.as_str()];
            let path = &target.key;
            if alias == *name {
                writeln!(path_dependencies, "{alias} = {{ path = \"../{path}\" }}").unwrap();
            } else {
                writeln!(
                    path_dependencies,
                    "{alias} = {{ path = \"../{path}\", package = \"{name}\" }}"
                )
                .unwrap();
            }
            if target.kind == ProjectKind::Library {
                namespaces.push(library_namespace(target)?);
            }
        }
        let package_name = &packages[key.as_str()];
        let mut resource_code = export_resources(&root, project, &mut output.assets)?;
        let mut files = match project.kind {
            ProjectKind::Desktop => {
                let sources = project
                    .screens
                    .iter()
                    .map(|(name, design, code)| (name.as_str(), design.as_str(), code.as_str()))
                    .collect::<Vec<_>>();
                let screen = crate::screen::export_workspace_screen_crate(
                    &sources,
                    project.initial_window.as_deref(),
                    package_name,
                    &namespaces,
                    &path_dependencies,
                )
                .map_err(|err| format!("Projeto `{key}`: {err}"))?;
                let base = project_dirs
                    .get(key)
                    .map_or_else(|| Path::new(key), PathBuf::as_path);
                for image in &screen.images {
                    let image = checked_relative(image).map_err(|err| {
                        format!("programa.invalid-resource-path: imagem `{image}`: {err}")
                    })?;
                    let bytes = read_asset(&root, &base.join(&image), key)?;
                    output
                        .assets
                        .push((format!("{key}/ui/{}", slash_path(&image)), bytes));
                }
                screen.files
            }
            ProjectKind::Console => {
                let manifest = format!(
                    "{}\n[dependencies]\n{path_dependencies}",
                    crate::cargo_package_header(package_name)
                );
                let sources = project
                    .sources
                    .iter()
                    .map(|(_, code)| code.as_str())
                    .collect::<Vec<_>>();
                let main = export_console_main(&sources, &namespaces).map_err(|diagnostics| {
                    let joined = sources.join("\n");
                    diagnostics
                        .iter()
                        .map(|d| d.render(&joined, key))
                        .collect::<Vec<_>>()
                        .join("\n")
                })?;
                vec![
                    ("Cargo.toml".into(), manifest),
                    ("src/main.rs".into(), main),
                ]
            }
            ProjectKind::Library | ProjectKind::Game => {
                let manifest = format!(
                    "{}\n[dependencies]\n{path_dependencies}",
                    crate::cargo_package_header(package_name)
                );
                let mut files = vec![("Cargo.toml".into(), manifest)];
                let mut code = if project.kind == ProjectKind::Game {
                    export_game_sources(project, &mut files)?
                } else if project.purpose == Some(Purpose::Resources) {
                    "#![allow(non_upper_case_globals)]\n".into()
                } else {
                    let sources = project
                        .sources
                        .iter()
                        .map(|(_, code)| code.as_str())
                        .collect::<Vec<_>>();
                    export_library_with_namespaces(&sources, &namespaces).map_err(
                        |diagnostics| {
                            let joined = sources.join("\n");
                            diagnostics
                                .iter()
                                .map(|d| d.render(&joined, key))
                                .collect::<Vec<_>>()
                                .join("\n")
                        },
                    )?
                };
                code.push_str(&resource_code);
                resource_code.clear();
                files.push(("src/lib.rs".into(), code));
                files
            }
        };
        if !resource_code.is_empty() {
            files.push((
                "src/lib.rs".into(),
                format!("#![allow(non_upper_case_globals)]\n{resource_code}"),
            ));
        }
        output.files.extend(
            files
                .into_iter()
                .map(|(path, text)| (format!("{key}/{path}"), text)),
        );
    }
    Ok(output)
}

/// Palavras especiais que nem mesmo `r#` pode representar como identificador.
fn needs_prefix(name: &str) -> bool {
    matches!(name, "_" | "crate" | "self" | "Self" | "super")
}

pub(crate) fn dependency_alias(key: &str) -> String {
    if needs_prefix(key)
        || key.starts_with("__ferro_dep_")
        || crate::screen::reserves_dependency_alias(key)
    {
        format!("__ferro_dep_{key}")
    } else {
        key.to_owned()
    }
}

fn library_namespace(project: &ProgramaCrate) -> Result<Namespace, String> {
    let functions = if project.purpose == Some(Purpose::Resources) {
        Vec::new()
    } else {
        declared_functions(
            &project
                .sources
                .iter()
                .map(|(_, code)| code.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
        )
    };
    let constants = project
        .resources
        .iter()
        .map(|(name, path, kind)| {
            let path = asset_filename(path)?;
            Ok(NamespaceConstant {
                name: name.clone(),
                ty: Type::Resource(*kind),
                resource: Some(ResourceRef {
                    path: format!("../{}/assets/{path}", project.key),
                    kind: *kind,
                }),
                value: None,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    // Registros e enums de biblioteca entre crates do workspace ainda não são
    // exportados: quem os usa recebe o erro de tipo desconhecido.
    Ok(Namespace {
        name: project.key.clone(),
        functions,
        constants,
        types: Vec::new(),
    })
}

fn export_game_sources(
    project: &ProgramaCrate,
    files: &mut Vec<(String, String)>,
) -> Result<String, String> {
    let mut code = format!(
        "//! {}\n\n",
        rust_run_unavailable_message(ProjectKind::Game).unwrap()
    );
    if let Some(window) = &project.game_window {
        writeln!(
            code,
            "pub const JANELA: (&str, i32, i32, i32) = ({:?}, {}, {}, {});",
            window.title, window.width, window.height, window.fps
        )
        .unwrap();
    }
    code.push_str("pub const FONTES_FERRO: &[(&str, &str)] = &[\n");
    for (relative, source) in &project.sources {
        let relative = checked_relative(relative)?;
        let relative = slash_path(&relative);
        let path = format!("ferro/{relative}");
        writeln!(code, "    ({relative:?}, include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/\", {path:?}))),").unwrap();
        files.push((path, source.clone()));
    }
    code.push_str("];\n");
    Ok(code)
}

fn asset_filename(path: &str) -> Result<String, String> {
    let relative = checked_relative(path)
        .map_err(|err| format!("programa.invalid-resource-path: `{path}`: {err}"))?;
    Ok(relative.file_name().unwrap().to_string_lossy().into_owned())
}

fn export_resources(
    root: &Path,
    project: &ProgramaCrate,
    assets: &mut Vec<(String, Vec<u8>)>,
) -> Result<String, String> {
    let mut code = String::new();
    let mut paths = BTreeMap::new();
    let mut names = BTreeSet::new();
    let key = &project.key;
    for (name, path, kind) in &project.resources {
        let filename = asset_filename(path)?;
        let relative = checked_relative(path)?;
        match paths.insert(filename.to_ascii_lowercase(), path) {
            Some(prior) if prior != path => {
                return Err(format!(
                    "O projeto `{key}` tem mais de um recurso com o arquivo `{filename}`."
                ));
            }
            Some(_) => {}
            None => assets.push((
                format!("{key}/assets/{filename}"),
                read_asset(root, &relative, key)?,
            )),
        }
        let bytes = format!("{name}_bytes");
        if !is_identifier(name)
            || needs_prefix(name)
            || !names.insert(name.clone())
            || (*kind == ResourceKind::Image && !names.insert(bytes.clone()))
        {
            return Err(format!(
                "Nome de recurso Rust inválido ou duplicado em `{key}`: `{name}`."
            ));
        }
        let name = if matches!(
            name.as_str(),
            "as" | "async"
                | "await"
                | "break"
                | "const"
                | "continue"
                | "dyn"
                | "else"
                | "enum"
                | "extern"
                | "false"
                | "fn"
                | "for"
                | "gen"
                | "if"
                | "impl"
                | "in"
                | "let"
                | "loop"
                | "match"
                | "mod"
                | "move"
                | "mut"
                | "pub"
                | "ref"
                | "return"
                | "static"
                | "struct"
                | "trait"
                | "true"
                | "type"
                | "union"
                | "unsafe"
                | "use"
                | "where"
                | "while"
                | "abstract"
                | "become"
                | "box"
                | "do"
                | "final"
                | "macro"
                | "override"
                | "priv"
                | "try"
                | "typeof"
                | "unsized"
                | "virtual"
                | "yield"
        ) {
            format!("r#{name}")
        } else {
            name.clone()
        };
        let suffix = format!("/assets/{filename}");
        writeln!(
            code,
            "pub const {name}: &'static str = concat!(env!(\"CARGO_MANIFEST_DIR\"), {suffix:?});"
        )
        .unwrap();
        if *kind == ResourceKind::Image {
            writeln!(code, "pub static {bytes}: &[u8] = include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), {suffix:?}));").unwrap();
        }
    }
    Ok(code)
}

fn checked_relative(value: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(value.replace('\\', "/"));
    if value.contains([':', '\0']) || !is_relative(&path) {
        Err(format!("caminho relativo inválido: `{value}`"))
    } else {
        Ok(path)
    }
}

fn is_relative(path: &Path) -> bool {
    path.components().next().is_some()
        && path.components().all(|c| matches!(c, Component::Normal(_)))
}

fn slash_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn read_asset(root: &Path, relative: &Path, key: &str) -> Result<Vec<u8>, String> {
    let invalid = |reason: &str| {
        format!(
            "programa.invalid-resource-path: `{}` em `{key}`: {reason}",
            relative.display()
        )
    };
    if !is_relative(relative) {
        return Err(invalid("caminho relativo inválido"));
    }
    let mut path = root.to_path_buf();
    let mut components = relative.components().peekable();
    while let Some(component) = components.next() {
        path.push(component);
        let metadata = fs::symlink_metadata(&path).map_err(|err| invalid(&err.to_string()))?;
        if (components.peek().is_some() && !metadata.is_dir())
            || (components.peek().is_none() && !metadata.is_file())
        {
            return Err(invalid("esperado arquivo regular, sem atalhos simbólicos"));
        }
    }
    let resolved = fs::canonicalize(&path).map_err(|err| invalid(&err.to_string()))?;
    if !resolved.starts_with(root) {
        return Err(invalid("fora da raiz do programa"));
    }
    let mut file = File::open(resolved).map_err(|err| invalid(&err.to_string()))?;
    if !file
        .metadata()
        .map_err(|err| invalid(&err.to_string()))?
        .is_file()
    {
        return Err(invalid("esperado arquivo regular"));
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|err| invalid(&err.to_string()))?;
    Ok(bytes)
}

/// Grava um workspace sem sobrescrever arquivos nem usar pastas de membros
/// ocupadas. Em caso de falha, remove só o que esta gravação criou.
pub fn write_programa_cargo(project: &ExportedPrograma, dir: &Path) -> Result<(), String> {
    match fs::symlink_metadata(dir.join("Cargo.toml")) {
        Ok(_) => return Err("A pasta escolhida já tem um Cargo.toml; escolha outra pasta.".into()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => return Err(format!("Não foi possível acessar o destino: {err}")),
    }
    let mut created = Vec::new();
    let result = (|| {
        ensure_directory(dir, &mut created)?;
        let files = project
            .files
            .iter()
            .map(|(path, content)| (path, content.as_bytes()))
            .chain(
                project
                    .assets
                    .iter()
                    .map(|(path, bytes)| (path, bytes.as_slice())),
            )
            .map(|(path, bytes)| checked_relative(path).map(|path| (path, bytes)))
            .collect::<Result<Vec<_>, _>>()?;
        // Arquivos que nem constam da exportação (build.rs, src/main.rs,
        // exemplos etc.) podem virar alvos Cargo se o membro já estiver ocupado.
        let members: BTreeSet<_> = files
            .iter()
            .filter_map(|(path, _)| {
                path.parent()
                    .unwrap()
                    .components()
                    .next()
                    .map(|component| component.as_os_str())
            })
            .collect();
        for member in members {
            check_member_destination(&dir.join(member))?;
        }
        for (relative, bytes) in files {
            let mut parent = dir.to_path_buf();
            for component in relative.parent().unwrap().components() {
                parent.push(component);
                ensure_directory(&parent, &mut created)?;
            }
            let target = dir.join(&relative);
            let error = |err| format!("Não foi possível gravar {}: {err}", target.display());
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&target)
                .map_err(error)?;
            created.push((target.clone(), false));
            file.write_all(bytes).map_err(error)?;
        }
        Ok(())
    })();
    if result.is_err() {
        for (path, is_dir) in created.into_iter().rev() {
            let _ = if is_dir {
                fs::remove_dir(path)
            } else {
                fs::remove_file(path)
            };
        }
    }
    result
}

fn check_member_destination(path: &Path) -> Result<(), String> {
    let error = |err| format!("Não foi possível acessar {}: {err}", path.display());
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => {
            if fs::read_dir(path)
                .map_err(error)?
                .next()
                .transpose()
                .map_err(error)?
                .is_none()
            {
                Ok(())
            } else {
                Err(format!(
                    "A pasta do membro `{}` não está vazia; escolha outro destino.",
                    path.display()
                ))
            }
        }
        Ok(_) => Err(format!(
            "O destino do membro `{}` não é uma pasta regular.",
            path.display()
        )),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(error(err)),
    }
}

fn ensure_directory(path: &Path, created: &mut Vec<(PathBuf, bool)>) -> Result<(), String> {
    if path.as_os_str().is_empty() {
        return Ok(());
    }
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(format!(
            "O destino `{}` não é uma pasta regular.",
            path.display()
        )),
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            if let Some(parent) = path.parent() {
                ensure_directory(parent, created)?;
            }
            fs::create_dir(path)
                .map_err(|err| format!("Não foi possível criar {}: {err}", path.display()))?;
            created.push((path.to_path_buf(), true));
            Ok(())
        }
        Err(err) => Err(format!(
            "Não foi possível acessar {}: {err}",
            path.display()
        )),
    }
}
