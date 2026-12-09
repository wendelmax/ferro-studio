use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use ferro_formatos::Kind;
use ferro_hir::{Diagnostic, SourceId, Span};
use ferro_projeto::programa::analyze_programa_manifest;
use ferro_projeto::project::{
    ProjectKind, Purpose, RESOURCES_DIR, ResourceKind as ManifestResourceKind, analyze_manifest,
};
use ferro_tela::scene::analyze_scene;

use crate::DiagnosticInfo;

use super::diagnostics::{DiagnosticList, project_start_span};
use super::paths::{
    checked_path, has_extension, is_implicit_tree_excluded, is_programa_manifest_entry,
    relative_name,
};
use super::validation::{
    check_builtin_keys, check_game_entries, check_initial, check_initial_executable,
    check_missing_references, check_pure_logic, check_references, check_resources,
};
use super::{Programa, Project, SceneFile, SourceFile};

/// Carrega e valida o programa inteiro. Qualquer erro de análise impede o
/// resultado; os diagnósticos são devolvidos na ordem em que foram encontrados.
pub fn load_programa(root: &Path) -> Result<Programa, Vec<Diagnostic>> {
    let mut loader = Loader::new(root);
    let programa = loader.load();
    if loader.diagnostics.has_errors() {
        return Err(loader.diagnostics.errors());
    }
    Ok(programa.expect("sem erros: o grafo foi carregado"))
}

/// Carrega um programa usando o texto atual de uma cena aberta no editor.
/// O caminho permanece relativo à raiz do programa e passa pelas mesmas
/// verificações de segurança dos caminhos declarados nos manifestos.
pub fn load_programa_with_scene_override(
    root: &Path,
    relative_path: &Path,
    source: &str,
) -> Result<Programa, Vec<DiagnosticInfo>> {
    let mut loader = Loader::new(root);
    loader.scene_override = Some((relative_path.to_path_buf(), source.to_owned()));
    let programa = loader.load();
    if loader.diagnostics.has_errors() {
        return Err(loader.diagnostics.infos());
    }
    Ok(programa.expect("sem erros: o grafo foi carregado"))
}

/// Versão do carregador para a interface: inclui arquivo, ajuda e correção.
pub fn diagnose_programa(root: &Path) -> Vec<DiagnosticInfo> {
    let mut loader = Loader::new(root);
    loader.load();
    loader.diagnostics.infos()
}

struct Loader {
    root: PathBuf,
    diagnostics: DiagnosticList,
    initial_key: String,
    /// Texto dos manifestos, para localizar diagnósticos e referências faltantes.
    manifest_files: BTreeMap<String, (PathBuf, String)>,
    scene_override: Option<(PathBuf, String)>,
    scene_override_path: Option<PathBuf>,
    scene_override_used: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Color {
    White,
    Gray,
    Black,
}

impl Loader {
    fn new(root: &Path) -> Self {
        Loader {
            root: root.to_path_buf(),
            diagnostics: DiagnosticList::new(root),
            initial_key: String::new(),
            manifest_files: BTreeMap::new(),
            scene_override: None,
            scene_override_path: None,
            scene_override_used: false,
        }
    }

    fn load(&mut self) -> Option<Programa> {
        let root = match fs::canonicalize(&self.root) {
            Ok(root) => root,
            Err(error) => {
                self.diagnostics.add(
                    Diagnostic::error(
                        "programa.invalid-root",
                        format!("Não foi possível abrir a raiz do programa: {error}"),
                        Span::default(),
                    ),
                    None,
                );
                return None;
            }
        };
        self.root = root.clone();
        self.diagnostics.set_root(root.clone());
        if let Some((relative, _)) = &self.scene_override {
            match checked_path(&root, &root, &relative.to_string_lossy()) {
                Ok(path) => self.scene_override_path = Some(path),
                Err(error) => {
                    self.diagnostics.add(
                        Diagnostic::error(
                            "programa.scene-override-path",
                            format!("Caminho da cena aberta inválido: {error}"),
                            Span::default(),
                        ),
                        None,
                    );
                    return None;
                }
            }
        }

        let programa_path = self.find_programa_file(&root)?;
        let programa_text = self.read(&programa_path)?;
        let analysis = analyze_programa_manifest(&programa_text);
        self.diagnostics
            .push_diagnostics(&analysis.diagnostics, &programa_path, &programa_text);
        let manifest = analysis.manifest?;

        let keys: BTreeSet<String> = manifest.projects.iter().map(|p| p.key.clone()).collect();
        self.initial_key = manifest.initial.clone();
        check_initial(
            &mut self.diagnostics,
            &manifest,
            &keys,
            &programa_path,
            &programa_text,
        );
        check_builtin_keys(&mut self.diagnostics, &keys, &programa_path, &programa_text);

        let mut projects = BTreeMap::new();
        for declared in &manifest.projects {
            let path = match checked_path(&root, &root, &declared.path) {
                Ok(path) if has_extension(&path, Kind::Manifest) => path,
                Ok(_) => {
                    self.diagnostics.add_file(
                        Diagnostic::error(
                            "programa.invalid-path",
                            format!(
                                "O projeto `{}` precisa apontar para um `.projeto`",
                                declared.key
                            ),
                            Span::default(),
                        ),
                        &programa_path,
                        &programa_text,
                    );
                    continue;
                }
                Err(reason) => {
                    self.diagnostics.add_file(
                        Diagnostic::error(
                            "programa.invalid-path",
                            format!("Caminho de `{}` inválido: {reason}", declared.key),
                            Span::default(),
                        )
                        .with_help("Use um caminho relativo, sem `..` e sem atalhos simbólicos."),
                        &programa_path,
                        &programa_text,
                    );
                    continue;
                }
            };
            let Some(text) = self.read(&path) else {
                continue;
            };
            let analysis = analyze_manifest(&text);
            self.diagnostics
                .push_diagnostics(&analysis.diagnostics, &path, &text);
            let Some(project_manifest) = analysis.manifest else {
                continue;
            };
            let references = project_manifest.references.clone();
            self.manifest_files
                .insert(declared.key.clone(), (path.clone(), text));
            projects.insert(
                declared.key.clone(),
                Project {
                    key: declared.key.clone(),
                    dir: path.parent().unwrap_or(&root).to_path_buf(),
                    path,
                    manifest: project_manifest,
                    references,
                },
            );
        }

        check_game_entries(
            &mut self.diagnostics,
            &self.manifest_files,
            &root,
            &projects,
        );
        check_resources(
            &mut self.diagnostics,
            &self.manifest_files,
            &root,
            &projects,
        );

        let order = self.topological_order(&projects)?;

        check_initial_executable(
            &mut self.diagnostics,
            &self.manifest_files,
            &self.initial_key,
            &projects,
        );
        check_references(
            &mut self.diagnostics,
            &self.manifest_files,
            &projects,
            &keys,
        );
        let sources = self.collect_sources(&root, &projects, &order);
        let scenes = self.collect_scenes(&root, &projects, &order);
        if let Some((relative, source)) = self
            .scene_override
            .as_ref()
            .filter(|_| !self.scene_override_used)
        {
            let path = root.join(relative);
            self.diagnostics.add_file(
                Diagnostic::error(
                    "programa.scene-override-not-in-game",
                    "A cena aberta não pertence a um projeto de jogo deste programa.",
                    Span::default(),
                ),
                &path,
                source,
            );
        }
        check_missing_references(
            &mut self.diagnostics,
            &self.manifest_files,
            &projects,
            &sources,
        );
        check_pure_logic(&mut self.diagnostics, &projects, &sources);

        if self.diagnostics.has_errors() {
            return None;
        }
        Some(Programa {
            root,
            name: manifest.name,
            initial: manifest.initial,
            order,
            projects,
            sources,
            scenes,
        })
    }

    fn find_programa_file(&mut self, root: &Path) -> Option<PathBuf> {
        let mut found: Vec<PathBuf> = match fs::read_dir(root) {
            Ok(entries) => entries
                .flatten()
                .filter(is_programa_manifest_entry)
                .map(|entry| entry.path())
                .collect(),
            Err(error) => {
                self.diagnostics.add(
                    Diagnostic::error(
                        "programa.invalid-root",
                        format!("Não foi possível listar a raiz do programa: {error}"),
                        Span::default(),
                    ),
                    None,
                );
                return None;
            }
        };
        found.sort();
        match found.as_slice() {
            [] => {
                self.diagnostics.add(
                    Diagnostic::error(
                        "programa.not-found",
                        "Não encontrei um arquivo `.programa` na raiz do programa",
                        Span::default(),
                    )
                    .with_help("Crie um arquivo `<nome>.programa` com a lista de projetos."),
                    None,
                );
                None
            }
            [path] => Some(path.clone()),
            many => {
                let names: Vec<String> = many
                    .iter()
                    .map(|path| {
                        path.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned()
                    })
                    .collect();
                self.diagnostics.add(
                    Diagnostic::error(
                        "programa.multiple",
                        format!(
                            "Encontrei {} arquivos `.programa` na raiz: {}",
                            names.len(),
                            names.join(", ")
                        ),
                        Span::default(),
                    )
                    .with_help("Mantenha um único `.programa` por pasta de programa."),
                    None,
                );
                None
            }
        }
    }

    fn read(&mut self, path: &Path) -> Option<String> {
        match fs::read_to_string(path) {
            Ok(text) => Some(text),
            Err(error) => {
                self.diagnostics.add_file(
                    Diagnostic::error(
                        "programa.read-error",
                        format!("Não foi possível ler `{}`: {error}", path.display()),
                        Span::default(),
                    ),
                    path,
                    "",
                );
                None
            }
        }
    }

    fn read_scene(&mut self, path: &Path) -> Option<String> {
        if self.scene_override_path.as_deref() == Some(path) {
            self.scene_override_used = true;
            return self
                .scene_override
                .as_ref()
                .map(|(_, source)| source.clone());
        }
        self.read(path)
    }

    fn topological_order(&mut self, projects: &BTreeMap<String, Project>) -> Option<Vec<String>> {
        let mut colors: BTreeMap<String, Color> = projects
            .keys()
            .map(|key| (key.clone(), Color::White))
            .collect();
        let mut stack: Vec<String> = Vec::new();
        let mut order = Vec::new();
        for key in projects.keys() {
            if colors[key] == Color::White
                && self
                    .visit(key, projects, &mut colors, &mut stack, &mut order)
                    .is_none()
            {
                return None;
            }
        }
        Some(order)
    }

    fn visit(
        &mut self,
        key: &str,
        projects: &BTreeMap<String, Project>,
        colors: &mut BTreeMap<String, Color>,
        stack: &mut Vec<String>,
        order: &mut Vec<String>,
    ) -> Option<()> {
        colors.insert(key.to_owned(), Color::Gray);
        stack.push(key.to_owned());
        for reference in &projects[key].references {
            if !projects.contains_key(reference) {
                continue;
            }
            match colors[reference] {
                Color::Gray => {
                    let start = stack.iter().position(|item| item == reference).unwrap_or(0);
                    let mut cycle: Vec<String> = stack[start..].to_vec();
                    cycle.push(reference.clone());
                    let (path, text) = self.manifest_files.get(key).cloned()?;
                    self.diagnostics.add_file(
                        Diagnostic::error(
                            "programa.cycle",
                            format!("Ciclo de referências: {}", cycle.join(" -> ")),
                            project_start_span(&text),
                        )
                        .with_help("Remova uma das referências para que o grafo seja acíclico."),
                        &path,
                        &text,
                    );
                    return None;
                }
                Color::White => {
                    self.visit(reference, projects, colors, stack, order)?;
                }
                Color::Black => {}
            }
        }
        stack.pop();
        colors.insert(key.to_owned(), Color::Black);
        order.push(key.to_owned());
        Some(())
    }

    fn collect_sources(
        &mut self,
        root: &Path,
        projects: &BTreeMap<String, Project>,
        order: &[String],
    ) -> Vec<SourceFile> {
        let mut sources = Vec::new();
        let source_extension = ferro_formatos::extension(Kind::Source);
        let project_dirs: BTreeSet<&Path> = projects.values().map(|p| p.dir.as_path()).collect();
        for key in order {
            let project = &projects[key];
            if matches!(
                project.manifest.kind,
                ProjectKind::Game | ProjectKind::Console
            ) {
                let entry = project
                    .manifest
                    .entry()
                    .and_then(|(entry, _)| checked_path(root, &project.dir, entry).ok());
                let Some(path) = entry else {
                    continue;
                };
                self.push_source(&mut sources, key, &path);
                continue;
            }
            let mut files = Vec::new();
            self.collect_fer_files(root, &project.dir, &project.dir, &project_dirs, &mut files);
            files.sort();
            for path in files {
                if path
                    .extension()
                    .is_some_and(|ext| ext.to_string_lossy().eq_ignore_ascii_case(source_extension))
                {
                    self.push_source(&mut sources, key, &path);
                }
            }
        }
        sources
    }

    fn collect_scenes(
        &mut self,
        root: &Path,
        projects: &BTreeMap<String, Project>,
        order: &[String],
    ) -> Vec<SceneFile> {
        let project_dirs: BTreeSet<&Path> = projects.values().map(|p| p.dir.as_path()).collect();
        let mut scenes = Vec::new();
        for key in order {
            let project = &projects[key];
            if project.manifest.kind != ProjectKind::Game
                && !(project.manifest.kind == ProjectKind::Library
                    && project.manifest.purpose == Some(Purpose::Game))
            {
                continue;
            }
            let mut files = Vec::new();
            self.collect_fer_files(root, &project.dir, &project.dir, &project_dirs, &mut files);
            files.sort();
            let resource_names = self.available_scene_resources(projects, key);
            for path in files.into_iter().filter(|path| {
                path.extension()
                    .is_some_and(|ext| ext.to_string_lossy().eq_ignore_ascii_case("cena"))
            }) {
                let Some(text) = self.read_scene(&path) else {
                    continue;
                };
                let analysis = analyze_scene(&text, Some(&resource_names));
                for mut diagnostic in analysis.diagnostics {
                    diagnostic.span.source = SourceId(scenes.len() as u32);
                    self.diagnostics.add_file(diagnostic, &path, &text);
                }
                if let Some(scene) = analysis.scene {
                    scenes.push(SceneFile {
                        project: key.clone(),
                        path,
                        scene,
                    });
                }
            }
        }
        scenes
    }

    fn available_scene_resources(
        &self,
        projects: &BTreeMap<String, Project>,
        project_key: &str,
    ) -> Vec<String> {
        let Some(project) = projects.get(project_key) else {
            return Vec::new();
        };
        let mut names = BTreeSet::new();
        for decl in &project.manifest.resources {
            if decl.kind == ManifestResourceKind::Image {
                names.insert(decl.name.clone());
            }
        }
        for reference in &project.references {
            if let Some(dependency) = projects.get(reference) {
                for decl in &dependency.manifest.resources {
                    if decl.kind == ManifestResourceKind::Image {
                        names.insert(decl.name.clone());
                    }
                }
            }
        }
        names.into_iter().collect()
    }

    fn collect_fer_files(
        &mut self,
        root: &Path,
        base: &Path,
        dir: &Path,
        project_dirs: &BTreeSet<&Path>,
        files: &mut Vec<PathBuf>,
    ) {
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(error) => {
                self.diagnostics.add_read_error(dir, error);
                return;
            }
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    self.diagnostics.add_read_error(dir, error);
                    continue;
                }
            };
            let path = entry.path();
            if is_implicit_tree_excluded(&entry.file_name()) {
                continue;
            }
            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(error) => {
                    self.diagnostics.add_read_error(&path, error);
                    continue;
                }
            };
            if metadata.file_type().is_symlink() {
                self.diagnostics.add_file(
                    Diagnostic::error(
                        "programa.invalid-path",
                        format!(
                            "Atalho simbólico não é permitido em `{}`",
                            relative_name(&self.root, &path)
                        ),
                        Span::default(),
                    )
                    .with_help("Use arquivos e pastas reais dentro da raiz do programa."),
                    &path,
                    "",
                );
                continue;
            }
            if metadata.is_dir() {
                if project_dirs.contains(path.as_path())
                    || path.file_name().and_then(|name| name.to_str()) == Some(RESOURCES_DIR)
                    || std::fs::read_dir(&path).is_ok_and(|entries| {
                        entries
                            .flatten()
                            .any(|entry| is_programa_manifest_entry(&entry))
                    })
                {
                    continue;
                }
                self.collect_fer_files(root, base, &path, project_dirs, files);
            } else if metadata.is_file() {
                let relative = path.strip_prefix(base).unwrap_or(&path);
                let as_text = relative.to_string_lossy().replace('\\', "/");
                match checked_path(root, base, &as_text) {
                    Ok(_) => files.push(path),
                    Err(reason) => {
                        self.diagnostics.add_file(
                            Diagnostic::error(
                                "programa.invalid-path",
                                format!(
                                    "Caminho de fonte inválido em `{}`: {reason}",
                                    relative_name(&self.root, &path)
                                ),
                                Span::default(),
                            ),
                            &path,
                            "",
                        );
                    }
                }
            }
        }
    }

    fn push_source(&mut self, sources: &mut Vec<SourceFile>, key: &str, path: &Path) {
        let Some(text) = self.read(path) else {
            return;
        };
        sources.push(SourceFile {
            id: SourceId(sources.len() as u32),
            project: key.to_owned(),
            path: path.to_path_buf(),
            text,
        });
    }
}
