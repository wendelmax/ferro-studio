//! Comandos do CLI para projetos desktop FERRO (ADR 0018): criar o projeto,
//! validar e formatar `.design` e `.projeto`.

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use ferro_hir::Diagnostic;
use ferro_projeto::project;

use ferro_formatos::Kind;

pub(crate) fn is_design_file(path: &Path) -> bool {
    ferro_formatos::kind_of(path, &[Kind::Design]).is_some()
}

/// Arquivos de marcação de projetos desktop: `.design` e `.projeto`.
pub(crate) fn is_markup_file(path: &Path) -> bool {
    ferro_formatos::classify_path(path).is_some_and(|m| m.kind().is_markup())
}

/// Texto do `.design` com o mesmo nome, quando `path` é o code-behind de uma
/// tela (`Nome.fer` ao lado de `Nome.design`).
pub(crate) fn code_behind_design(path: &Path) -> Option<String> {
    let design = path.with_extension(ferro_tela::FILE_EXTENSION);
    design
        .is_file()
        .then(|| fs::read_to_string(design).ok())
        .flatten()
}

/// Diagnósticos de um `.design`, `.cena` ou `.projeto`. No manifesto, também
/// confere se a janela inicial (num aplicativo) ou a entrada (num jogo) existe
/// na pasta dele.
pub(crate) fn diagnose(path: &Path, source: &str) -> Vec<Diagnostic> {
    if is_design_file(path) {
        return ferro_tela::analyze(source).diagnostics;
    }
    if ferro_formatos::kind_of(path, &[Kind::Scene]).is_some() {
        return ferro_tela::scene::analyze_scene(source, None).diagnostics;
    }
    let analysis = project::analyze_manifest(source);
    let mut diagnostics = analysis.diagnostics;
    if let Some(manifest) = analysis.manifest {
        let folder = path.parent().filter(|p| !p.as_os_str().is_empty());
        let designs = design_files(folder.unwrap_or(Path::new(".")));
        let names: Vec<&str> = designs.iter().map(String::as_str).collect();
        diagnostics.extend(project::check_start_window(&manifest, &names));
        if let Some(game) = &manifest.game {
            let entry = folder.unwrap_or(Path::new(".")).join(&game.entry);
            let found = entry.is_file().then_some(game.entry.as_str());
            diagnostics.extend(project::check_entry(&manifest, found.as_slice()));
        }
    }
    diagnostics
}

/// Os `.design` das telas do projeto, em pasta (`Nome.tela/Nome.design`) ou
/// soltos, relativos à pasta do projeto.
fn design_files(folder: &Path) -> Vec<String> {
    project::list_screens(folder)
        .into_iter()
        .filter_map(|screen| {
            let relative = screen.design.strip_prefix(folder).ok()?;
            relative.to_str().map(|path| path.replace('\\', "/"))
        })
        .collect()
}

/// `ferro novo --desktop <pasta> [--nome "Nome do App"]` e
/// `ferro novo --jogo <pasta> [--nome "Nome do Jogo"]`.
pub(crate) fn new_project(args: &[String], game: bool) -> ExitCode {
    let usage = || {
        if game {
            eprintln!("uso: ferro novo --jogo <pasta> [--nome \"Nome do jogo\"]");
        } else {
            eprintln!(
                "uso: ferro novo --desktop <pasta> [--nome \"Nome do aplicativo\"] [--exemplo contador]"
            );
        }
        ExitCode::FAILURE
    };
    let mut folder: Option<&str> = None;
    let mut name: Option<&str> = None;
    let mut example: Option<&str> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--nome" => {
                let Some(value) = args.get(index + 1) else {
                    return usage();
                };
                name = Some(value);
                index += 2;
            }
            "--exemplo" => {
                let Some(value) = args.get(index + 1) else {
                    return usage();
                };
                example = Some(value);
                index += 2;
            }
            "-h" | "--help" => return usage(),
            other if folder.is_none() => {
                folder = Some(other);
                index += 1;
            }
            _ => return usage(),
        }
    }
    let Some(folder) = folder else {
        return usage();
    };
    let folder = Path::new(folder);
    let name = match name {
        Some(name) => name.to_owned(),
        None => match folder.file_name().and_then(|n| n.to_str()) {
            Some(name) => name.to_owned(),
            None => {
                eprintln!("{}: informe o nome com --nome", folder.display());
                return ExitCode::FAILURE;
            }
        },
    };

    let template = match (game, example) {
        (true, Some(_)) => return usage(),
        (true, None) => project::game_template(&name).map_err(|e| e.to_string()),
        (false, Some(id)) => project::example_template(id, &name).map_err(|e| e.to_string()),
        (false, None) => project::desktop_template(&name).map_err(|e| e.to_string()),
    };
    let template = match template {
        Ok(template) => template,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };

    write_template(folder, &name, "projeto", template)
}

pub(crate) fn new_programa(args: &[String]) -> ExitCode {
    let (folder, game, console) = match args {
        [folder] if !folder.starts_with('-') => (Path::new(folder), false, false),
        [folder, flag] if !folder.starts_with('-') && flag == "--jogo" => {
            (Path::new(folder), true, false)
        }
        [folder, flag] if !folder.starts_with('-') && flag == "--console" => {
            (Path::new(folder), false, true)
        }
        _ => {
            eprintln!("uso: ferro novo --programa <pasta> [--jogo | --console]");
            return ExitCode::FAILURE;
        }
    };
    let built = (|| {
        let name = folder_name(folder)?;
        if console {
            // O aplicativo de console `App`, com as regras na biblioteca `Regras`.
            let spec = project::ProgramaSpec {
                programa_name: name.to_owned(),
                project_name: "App".into(),
                game: false,
                console: true,
                logic: true,
                resources: false,
            };
            return Ok((
                name,
                project::programa_template(&spec)
                    .map_err(|e| e.to_string())?
                    .0,
            ));
        }
        if game {
            return Ok((
                name,
                project::game_template(name).map_err(|e| e.to_string())?,
            ));
        }
        let key = "App";
        let mut template = project::desktop_template(key).map_err(|e| e.to_string())?;
        let prefix = |path: &str| format!("{key}/{path}");
        for directory in &mut template.directories {
            *directory = prefix(directory);
        }
        for file in &mut template.files {
            file.path = prefix(&file.path);
        }
        for asset in &mut template.assets {
            asset.path = prefix(&asset.path);
        }
        let manifest = format!(
            "<Programa Nome=\"{}\" Formato=\"1\" ProjetoInicial=\"{key}\">\n\
             <Projeto Nome=\"{key}\" Caminho=\"{key}/{}.projeto\" />\n\
             </Programa>\n",
            escape_name(name),
            project::file_stem(key),
        );
        template
            .files
            .insert(0, manifest_file(name, Kind::Programa, &manifest)?);
        Ok((name, template))
    })();
    write_new(folder, "programa", built)
}

pub(crate) fn new_library(args: &[String]) -> ExitCode {
    let (folder, purpose) = match args {
        [folder] if !folder.starts_with('-') => (Path::new(folder), "Logica"),
        [folder, flag, purpose] if !folder.starts_with('-') && flag == "--finalidade" => {
            let purpose = match purpose.as_str() {
                "logica" => "Logica",
                "recursos" => "Recursos",
                "jogo" => "Jogo",
                _ => {
                    eprintln!("finalidade inválida: use logica, recursos ou jogo");
                    return ExitCode::FAILURE;
                }
            };
            (Path::new(folder), purpose)
        }
        _ => {
            eprintln!("uso: ferro novo --biblioteca <pasta> [--finalidade logica|recursos|jogo]");
            return ExitCode::FAILURE;
        }
    };
    let built = (|| {
        let name = folder_name(folder)?;
        let source = format!(
            "<Projeto Nome=\"{}\" Tipo=\"Biblioteca\" Versao=\"0.1.0\" Finalidade=\"{purpose}\" />\n",
            escape_name(name),
        );
        Ok((
            name,
            project::Template {
                files: vec![manifest_file(name, Kind::Manifest, &source)?],
                assets: Vec::new(),
                directories: if purpose == "Recursos" {
                    vec![project::RESOURCES_DIR.to_owned()]
                } else {
                    Vec::new()
                },
            },
        ))
    })();
    write_new(folder, "biblioteca", built)
}

fn folder_name(folder: &Path) -> Result<&str, String> {
    let name = folder
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("{}: a pasta precisa ter um nome", folder.display()))?;
    project::validate_project_name(name).map_err(|e| e.to_string())?;
    Ok(name.trim())
}

fn escape_name(name: &str) -> String {
    name.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn manifest_file(name: &str, kind: Kind, source: &str) -> Result<project::TemplateFile, String> {
    Ok(project::TemplateFile {
        path: format!(
            "{}.{}",
            project::file_stem(name),
            ferro_formatos::extension(kind)
        ),
        content: ferro_tela::format_source(source)
            .map_err(|d| format!("modelo inválido: {}", d.message))?,
    })
}

fn write_new(
    folder: &Path,
    label: &str,
    built: Result<(&str, project::Template), String>,
) -> ExitCode {
    match built {
        Ok((name, template)) => write_template(folder, name, label, template),
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn write_template(folder: &Path, name: &str, label: &str, template: project::Template) -> ExitCode {
    if folder.exists() {
        let empty = fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_none());
        if !folder.is_dir() || !empty {
            eprintln!(
                "{}: a pasta já existe e não está vazia; escolha outra pasta",
                folder.display()
            );
            return ExitCode::FAILURE;
        }
    }

    let result = (|| -> std::io::Result<()> {
        fs::create_dir_all(folder)?;
        for directory in &template.directories {
            fs::create_dir_all(folder.join(directory))?;
        }
        for file in &template.files {
            fs::write(folder.join(&file.path), &file.content)?;
        }
        for asset in &template.assets {
            fs::write(folder.join(&asset.path), asset.content)?;
        }
        Ok(())
    })();
    match result {
        Ok(()) => {
            println!("{}: {label} \"{}\" criado", folder.display(), name.trim());
            for file in &template.files {
                println!("  {}", file.path);
            }
            for asset in &template.assets {
                println!("  {}", asset.path);
            }
            for directory in &template.directories {
                println!("  {directory}/");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!(
                "{}: não foi possível criar {label}: {error}",
                folder.display()
            );
            ExitCode::FAILURE
        }
    }
}

/// Formata um `.design`, `.programa` ou `.projeto`.
pub(crate) fn format_markup(path: &Path, source: &str, check_only: bool) -> ExitCode {
    let file = path.display();
    let formatted = match ferro_tela::format_source(source) {
        Ok(formatted) => formatted,
        Err(diagnostic) => {
            eprintln!("{}", diagnostic.render(source, &file.to_string()));
            eprintln!("{file}: não foi possível formatar (corrija o erro de sintaxe primeiro)");
            return ExitCode::FAILURE;
        }
    };
    if formatted == source {
        println!("{file}: já formatado");
        return ExitCode::SUCCESS;
    }
    if check_only {
        eprintln!("{file}: precisa de formatação");
        return ExitCode::FAILURE;
    }
    match fs::write(path, formatted) {
        Ok(()) => {
            println!("{file}: formatado");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{file}: não foi possível gravar: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnose_validates_valid_scene_without_errors() {
        let source = r#"<Cena Nome="Fase1" Largura="100" Altura="100">
    <Objeto Nome="titulo" Tipo="Texto" Texto="Olá, mundo" X="4" Y="8" Largura="80" Altura="20" />
</Cena>"#;
        let diagnostics = diagnose(Path::new("fase1.cena"), source);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }
}
