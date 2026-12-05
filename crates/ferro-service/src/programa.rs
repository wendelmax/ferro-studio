//! Carregador seguro do grafo de projetos de um `.programa`.
//!
//! Todo caminho do manifesto é relativo à raiz do programa. Antes de abrir
//! qualquer arquivo, cada componente é verificado com `symlink_metadata` e o
//! resultado é canonicalizado dentro da raiz: um atalho simbólico, `..` ou um
//! componente absoluto nunca é seguido.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use ferro_formatos::Kind;
use ferro_frontend::{
    LowerOptions, Namespace, NamespaceConstant, NamespaceFunction, NamespaceType,
    NamespaceTypeKind, declared_namespace, has_entry, lower_with, module_uses,
};
use ferro_hir::{
    Diagnostic, NamespaceValue, Program, ResourceKind, ResourceRef, Severity, SourceId, Span, Type,
    TypeId,
};
use ferro_projeto::programa::{ProgramaManifest, analyze_programa_manifest};
use ferro_projeto::project::{
    Manifest, ProjectKind, Purpose, RESOURCES_DIR, ResourceDecl,
    ResourceKind as ManifestResourceKind, analyze_manifest,
};
use ferro_tela::scene::{Scene, SceneObject, analyze_scene};

use crate::{DiagnosticInfo, LineIndex, QuickFix, describe_with};

/// Namespace embutido da linguagem: uma chave de projeto não pode redefini-lo.
const BUILTIN_KEYS: &[&str] = &[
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

#[derive(Debug, Clone)]
pub struct Project {
    pub key: String,
    pub dir: PathBuf,
    pub path: PathBuf,
    pub manifest: Manifest,
    pub references: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub id: SourceId,
    pub project: String,
    pub path: PathBuf,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct SceneFile {
    pub project: String,
    pub path: PathBuf,
    pub scene: Scene,
}

#[derive(Debug, Clone)]
pub struct Programa {
    pub root: PathBuf,
    pub name: String,
    pub initial: String,
    pub order: Vec<String>,
    pub projects: BTreeMap<String, Project>,
    pub sources: Vec<SourceFile>,
    pub scenes: Vec<SceneFile>,
}

impl Programa {
    /// Recursos declarados por uma biblioteca, sem depender de `.fer` gerado.
    pub fn resources_for(&self, project_key: &str) -> &[ResourceDecl] {
        self.projects
            .get(project_key)
            .map(|project| project.manifest.resources.as_slice())
            .unwrap_or(&[])
    }

    pub fn initial_project(&self) -> &Project {
        &self.projects[&self.initial]
    }

    /// Membros da biblioteca declarados nas fontes e no inventário do programa.
    pub fn library_namespace(&self, key: &str) -> Option<Namespace> {
        // A mesma montagem da análise: em ordem de dependência, com os tipos.
        let keys: BTreeSet<String> = self.projects.keys().cloned().collect();
        let sources: Vec<&SourceFile> = self.sources.iter().collect();
        project_namespaces(self, &keys, &sources)
            .into_iter()
            .find(|namespace| namespace.name == key)
    }
}

/// Carrega e valida o programa inteiro. Qualquer erro de análise impede o
/// resultado; os diagnósticos são devolvidos na ordem em que foram encontrados.
pub fn load_programa(root: &Path) -> Result<Programa, Vec<Diagnostic>> {
    let mut loader = Loader::new(root);
    let programa = loader.load();
    if loader.has_errors() {
        return Err(loader.errors());
    }
    Ok(programa.expect("sem erros: o grafo foi carregado"))
}

/// Descreve os crates usando o programa já carregado, na ordem do grafo.
pub fn export_description(
    programa: &Programa,
) -> Result<Vec<ferro_rust::programa::ProgramaCrate>, String> {
    programa
        .order
        .iter()
        .map(|key| {
            let project = &programa.projects[key];
            let manifest = &project.manifest;
            let sources = programa
                .sources
                .iter()
                .filter(|source| &source.project == key);
            let mut screens = Vec::new();
            if manifest.kind == ProjectKind::Desktop {
                for screen in ferro_projeto::project::list_screens(&project.dir) {
                    let path = relative_name(&programa.root, &screen.design);
                    let design = checked_path(&programa.root, &programa.root, &path)?;
                    if !design.is_file() {
                        return Err(format!("O design `{path}` não é um arquivo regular."));
                    }
                    let design = fs::read_to_string(design)
                        .map_err(|error| format!("Não foi possível ler `{path}`: {error}"))?;
                    let code = sources
                        .clone()
                        .find(|source| source.path == screen.code)
                        .map(|source| source.text.clone())
                        .unwrap_or_default();
                    screens.push((screen.name, design, code));
                }
            }
            let resources = programa
                .resources_for(key)
                .iter()
                .map(|decl| {
                    let resource = resource_ref(programa, project, decl);
                    (decl.name.clone(), resource.path, resource.kind)
                })
                .collect();
            Ok(ferro_rust::programa::ProgramaCrate {
                key: key.clone(),
                package_name: ferro_rust::cargo_package_name(&manifest.name),
                kind: manifest.kind,
                purpose: manifest.purpose,
                screens,
                sources: sources
                    .map(|source| {
                        (
                            relative_name(&project.dir, &source.path),
                            source.text.clone(),
                        )
                    })
                    .collect(),
                references: project.references.clone(),
                resources,
                initial_window: (!manifest.start_window.is_empty())
                    .then(|| manifest.start_window.clone()),
                game_window: manifest.game.as_ref().map(|game| game.window.clone()),
            })
        })
        .collect()
}

/// Erro tipado na exportação de um `.programa` para workspace Cargo.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProgramaExportError {
    #[error("O projeto `{key}` está fora da raiz do programa.")]
    ProjectOutsideRoot { key: String },
    #[error("{0}")]
    Export(String),
}

/// Exporta os arquivos sem presumir que a chave é o nome da pasta de origem.
pub fn export_cargo(
    programa: &Programa,
) -> Result<ferro_rust::ExportedPrograma, ProgramaExportError> {
    let dirs = programa
        .projects
        .iter()
        .map(|(key, project)| {
            project
                .dir
                .strip_prefix(&programa.root)
                .map(|dir| (key.clone(), dir.to_path_buf()))
                .map_err(|_| ProgramaExportError::ProjectOutsideRoot { key: key.clone() })
        })
        .collect::<Result<BTreeMap<_, _>, _>>()?;
    ferro_rust::programa::export_programa_cargo_with_project_dirs(
        &programa.root,
        &export_description(programa).map_err(ProgramaExportError::Export)?,
        &programa.initial,
        &dirs,
    )
    .map_err(ProgramaExportError::Export)
}

/// Versão do carregador para a interface: inclui arquivo, ajuda e correção.
pub fn diagnose_programa(root: &Path) -> Vec<DiagnosticInfo> {
    let mut loader = Loader::new(root);
    loader.load();
    loader.infos()
}

#[derive(Clone)]
struct Item {
    diagnostic: Diagnostic,
    file: Option<String>,
    text: String,
    fix: Option<QuickFix>,
}

struct Loader {
    root: PathBuf,
    items: Vec<Item>,
    initial_key: String,
    /// Texto dos manifestos, para localizar diagnósticos e referências faltantes.
    manifest_files: BTreeMap<String, (PathBuf, String)>,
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
            items: Vec::new(),
            initial_key: String::new(),
            manifest_files: BTreeMap::new(),
        }
    }

    fn load(&mut self) -> Option<Programa> {
        let root = match fs::canonicalize(&self.root) {
            Ok(root) => root,
            Err(error) => {
                self.add(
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

        let programa_path = self.find_programa_file(&root)?;
        let programa_text = self.read(&programa_path)?;
        let analysis = analyze_programa_manifest(&programa_text);
        self.push_diagnostics(&analysis.diagnostics, &programa_path, &programa_text);
        let manifest = analysis.manifest?;

        let keys: BTreeSet<String> = manifest.projects.iter().map(|p| p.key.clone()).collect();
        self.initial_key = manifest.initial.clone();
        self.check_initial(&manifest, &keys, &programa_path, &programa_text);
        for key in &keys {
            if BUILTIN_KEYS.contains(&key.as_str()) {
                self.add_file(
                    Diagnostic::error(
                        "programa.builtin-key",
                        format!("A chave `{key}` é um namespace embutido da linguagem"),
                        Span::default(),
                    )
                    .with_help(format!("Escolha outra chave, por exemplo `{}Util`.", key)),
                    &programa_path,
                    &programa_text,
                );
            }
        }

        let mut projects = BTreeMap::new();
        for declared in &manifest.projects {
            let path = match checked_path(&root, &root, &declared.path) {
                Ok(path) if has_extension(&path, Kind::Manifest) => path,
                Ok(_) => {
                    self.add_file(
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
                    self.add_file(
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
            self.push_diagnostics(&analysis.diagnostics, &path, &text);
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

        self.check_game_entries(&root, &projects);
        self.check_resources(&root, &projects);

        let order = self.topological_order(&projects)?;

        self.check_initial_executable(&projects);
        self.check_references(&projects, &keys);
        let sources = self.collect_sources(&root, &projects, &order);
        let scenes = self.collect_scenes(&root, &projects, &order);
        self.check_missing_references(&projects, &sources);
        self.check_pure_logic(&projects, &sources);

        if self.has_errors() {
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
                self.add(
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
                self.add(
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
                self.add(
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
                self.add_file(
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

    fn check_initial(
        &mut self,
        manifest: &ProgramaManifest,
        keys: &BTreeSet<String>,
        path: &Path,
        text: &str,
    ) {
        if keys.contains(&manifest.initial) {
            return;
        }
        let help = match closest_key(&manifest.initial, keys.iter().map(String::as_str)) {
            Some(suggestion) => format!("Você quis dizer `{suggestion}`?"),
            None => format!(
                "Chaves declaradas: {}.",
                keys.iter().cloned().collect::<Vec<_>>().join(", ")
            ),
        };
        self.add_file(
            Diagnostic::error(
                "programa.unknown-initial",
                format!(
                    "O projeto inicial `{}` não está declarado no `.programa`",
                    manifest.initial
                ),
                Span::default(),
            )
            .with_help(help),
            path,
            text,
        );
    }

    fn check_references(&mut self, projects: &BTreeMap<String, Project>, keys: &BTreeSet<String>) {
        for project in projects.values() {
            let Some((path, text)) = self.manifest_files.get(&project.key).cloned() else {
                continue;
            };
            let owner_span = project_start_span(&text);
            for reference in &project.references {
                if !keys.contains(reference) {
                    let help = match closest_key(reference, keys.iter().map(String::as_str)) {
                        Some(suggestion) => format!("Você quis dizer `{suggestion}`?"),
                        None => format!(
                            "Chaves declaradas: {}.",
                            keys.iter().cloned().collect::<Vec<_>>().join(", ")
                        ),
                    };
                    self.add_file(
                        Diagnostic::error(
                            "programa.unknown-reference",
                            format!(
                                "O projeto `{}` referencia `{}`, que não existe no programa",
                                project.key, reference
                            ),
                            owner_span,
                        )
                        .with_help(help),
                        &path,
                        &text,
                    );
                    continue;
                }
                let Some(target) = projects.get(reference) else {
                    continue;
                };
                if project.manifest.kind != ProjectKind::Library {
                    continue;
                }
                match project.manifest.purpose {
                    Some(Purpose::Logic)
                        if target.manifest.kind == ProjectKind::Library
                            && target.manifest.purpose == Some(Purpose::Game) =>
                    {
                        self.add_file(
                            Diagnostic::error(
                                "programa.library-reference",
                                format!(
                                    "A biblioteca de lógica `{}` não pode referenciar a biblioteca de jogo `{}`",
                                    project.key, reference
                                ),
                                owner_span,
                            )
                            .with_help(
                                "As regras não dependem do desenho: a biblioteca de jogo é que usa a de lógica.",
                            ),
                            &path,
                            &text,
                        );
                    }
                    Some(Purpose::Game) if target.manifest.kind != ProjectKind::Library => {
                        self.add_file(
                            Diagnostic::error(
                                "programa.library-reference",
                                format!(
                                    "A biblioteca de jogo `{}` não pode referenciar o executável `{}`",
                                    project.key, reference
                                ),
                                owner_span,
                            )
                            .with_help("Bibliotecas só podem referenciar bibliotecas."),
                            &path,
                            &text,
                        );
                    }
                    Some(Purpose::Logic) if target.manifest.kind != ProjectKind::Library => {
                        self.add_file(
                            Diagnostic::error(
                                "programa.library-reference",
                                format!(
                                    "A biblioteca de lógica `{}` não pode referenciar o executável `{}`",
                                    project.key, reference
                                ),
                                owner_span,
                            )
                            .with_help("Bibliotecas de lógica só podem referenciar bibliotecas."),
                            &path,
                            &text,
                        );
                    }
                    Some(Purpose::Resources)
                        if !(target.manifest.kind == ProjectKind::Library
                            && target.manifest.purpose == Some(Purpose::Logic)) =>
                    {
                        self.add_file(
                            Diagnostic::error(
                                "programa.library-reference",
                                format!(
                                    "A biblioteca de recursos `{}` só pode referenciar bibliotecas de lógica, não `{}`",
                                    project.key, reference
                                ),
                                owner_span,
                            )
                            .with_help("Use `Tipo=\"Biblioteca\" Finalidade=\"Logica\"`."),
                            &path,
                            &text,
                        );
                    }
                    _ => {}
                }
            }
        }
    }

    fn check_game_entries(&mut self, root: &Path, projects: &BTreeMap<String, Project>) {
        for project in projects.values() {
            let Some((entry, entry_span)) = project.manifest.entry() else {
                continue;
            };
            let what = if project.manifest.kind == ProjectKind::Console {
                "aplicativo de console"
            } else {
                "jogo"
            };
            let valid = checked_path(root, &project.dir, entry).is_ok_and(|path| path.is_file());
            if valid {
                continue;
            }
            let Some((path, text)) = self.manifest_files.get(&project.key).cloned() else {
                continue;
            };
            self.add_file(
                Diagnostic::error(
                    "projeto.missing-entry",
                    format!(
                        "O arquivo de entrada `{}` do {what} `{}` não existe dentro da raiz",
                        entry, project.key
                    ),
                    entry_span,
                )
                .with_help(
                    "Crie o arquivo ou aponte `Entrada` para um `.fer` da pasta do projeto.",
                ),
                &path,
                &text,
            );
        }
    }

    fn check_resources(&mut self, root: &Path, projects: &BTreeMap<String, Project>) {
        for project in projects.values() {
            let Some((path, text)) = self.manifest_files.get(&project.key).cloned() else {
                continue;
            };
            for resource in &project.manifest.resources {
                let reason = match checked_path(root, &project.dir, &resource.path) {
                    Ok(path) if path.is_file() => continue,
                    Ok(_) => "o arquivo não existe".to_owned(),
                    Err(reason) => reason,
                };
                self.add_file(
                    Diagnostic::error(
                        "programa.invalid-resource-path",
                        format!(
                            "O recurso `{}` de `{}` tem caminho inválido: {} (\"{}\")",
                            resource.name, project.key, reason, resource.path
                        ),
                        Span::default(),
                    )
                    .with_help(
                        "Use um caminho relativo dentro da pasta do projeto, sem `..` e sem atalhos.",
                    ),
                    &path,
                    &text,
                );
            }
        }
    }

    fn check_initial_executable(&mut self, projects: &BTreeMap<String, Project>) {
        let Some(project) = projects.get(&self.initial_key) else {
            return;
        };
        if project.manifest.kind != ProjectKind::Library {
            return;
        }
        let Some((path, text)) = self.manifest_files.get(&self.initial_key).cloned() else {
            return;
        };
        self.add_file(
            Diagnostic::error(
                "programa.initial-not-executable",
                format!(
                    "O projeto inicial `{}` é uma biblioteca e não pode ser executado",
                    self.initial_key
                ),
                Span::default(),
            )
            .with_help("Escolha um projeto `Desktop`, `Jogo` ou `Console` em `ProjetoInicial`."),
            &path,
            &text,
        );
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
                    self.add_file(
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
                let Some(text) = self.read(&path) else {
                    continue;
                };
                let analysis = analyze_scene(&text, Some(&resource_names));
                for mut diagnostic in analysis.diagnostics {
                    diagnostic.span.source = SourceId(scenes.len() as u32);
                    self.add_file(diagnostic, &path, &text);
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
                self.add_read_error(dir, error);
                return;
            }
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    self.add_read_error(dir, error);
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
                    self.add_read_error(&path, error);
                    continue;
                }
            };
            if metadata.file_type().is_symlink() {
                self.add_file(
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
                        self.add_file(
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

    /// Biblioteca de lógica não desenha nem lê a entrada: é o que separa as
    /// regras do visual. Quem desenha é o jogo ou uma biblioteca de jogo.
    fn check_pure_logic(&mut self, projects: &BTreeMap<String, Project>, sources: &[SourceFile]) {
        const MULTIMEDIA: &[&str] = &["Graficos", "Teclado", "Mouse", "Sons"];
        for source in sources {
            let Some(project) = projects.get(&source.project) else {
                continue;
            };
            let console = project.manifest.kind == ProjectKind::Console;
            let pure = console
                || (project.manifest.kind == ProjectKind::Library
                    && project.manifest.purpose == Some(Purpose::Logic));
            if !pure {
                continue;
            }
            if let Some((module, span)) = module_uses(&source.text, MULTIMEDIA).into_iter().next() {
                let text = source.text.clone();
                if console {
                    self.add_file(
                        Diagnostic::error(
                            "programa.console-multimedia",
                            format!(
                                "O aplicativo de console `{}` não usa `{module}`: ele roda no terminal, sem janela",
                                source.project
                            ),
                            span,
                        )
                        .with_help("Para desenhar e ler o teclado em tempo real, crie um projeto `Tipo=\"Jogo\"`."),
                        &source.path,
                        &text,
                    );
                    continue;
                }
                self.add_file(
                    Diagnostic::error(
                        "programa.logic-multimedia",
                        format!(
                            "A biblioteca de lógica `{}` não usa `{module}`: só regras, sem desenho nem entrada",
                            source.project
                        ),
                        span,
                    )
                    .with_help(
                        "Passe o desenho para o jogo, ou use `Finalidade=\"Jogo\"` numa biblioteca de componentes de jogo.",
                    ),
                    &source.path,
                    &text,
                );
            }
        }
    }

    fn check_missing_references(
        &mut self,
        projects: &BTreeMap<String, Project>,
        sources: &[SourceFile],
    ) {
        // O lexer é a autoridade do compilador: comentários e cadeias não
        // contam como uso, então um `Sprites.jogador` escrito só neles não
        // deve exigir `<Referencia>`.
        let resource_keys: Vec<&str> = projects
            .values()
            .filter(|project| !project.manifest.resources.is_empty())
            .map(|project| project.key.as_str())
            .collect();
        for source in sources {
            let Some(consumer) = projects.get(&source.project) else {
                continue;
            };
            let mut reported = BTreeSet::new();
            for (used, _span) in module_uses(&source.text, &resource_keys) {
                if consumer.references.contains(&used) || !reported.insert(used.clone()) {
                    continue;
                }
                let Some((path, text)) = self.manifest_files.get(&source.project).cloned() else {
                    continue;
                };
                self.add_fix_file(
                    Diagnostic::error(
                        "programa.missing-reference",
                        format!(
                            "O projeto `{}` precisa de `<Referencia Projeto=\"{}\" />` em `{}`",
                            used, used, source.project
                        ),
                        project_start_span(&text),
                    )
                    .with_help(format!(
                        "Acrescente `<Referencia Projeto=\"{}\" />` ao manifesto de `{}`.",
                        used, source.project
                    )),
                    &path,
                    &text,
                    QuickFix::AddReference { project: used },
                );
            }
        }
    }

    fn push_diagnostics(&mut self, diagnostics: &[Diagnostic], path: &Path, text: &str) {
        for diagnostic in diagnostics {
            // O manifesto rejeita `..`/absoluto antes de montar a struct; o
            // carregador fala a língua do grafo também nesse caso.
            let diagnostic = if diagnostic.code == "projeto.invalid-resource-path" {
                Diagnostic::error(
                    "programa.invalid-resource-path",
                    diagnostic.message.clone(),
                    diagnostic.span,
                )
                .with_help(
                    "Use um caminho relativo dentro da pasta do projeto, sem `..` e sem atalhos.",
                )
            } else {
                diagnostic.clone()
            };
            self.add_file(diagnostic, path, text);
        }
    }

    fn add_file(&mut self, diagnostic: Diagnostic, path: &Path, text: &str) {
        let file = relative_name(&self.root, path);
        self.add(diagnostic, Some((file, text.to_owned())));
    }

    fn add_fix_file(&mut self, diagnostic: Diagnostic, path: &Path, text: &str, fix: QuickFix) {
        let file = relative_name(&self.root, path);
        self.add_with_fix(diagnostic, Some((file, text.to_owned())), Some(fix));
    }

    fn add_read_error(&mut self, path: &Path, error: impl std::fmt::Display) {
        self.add_file(
            Diagnostic::error(
                "programa.read-error",
                format!(
                    "Não foi possível ler `{}`: {error}",
                    relative_name(&self.root, path)
                ),
                Span::default(),
            ),
            path,
            "",
        );
    }

    fn add(&mut self, diagnostic: Diagnostic, file: Option<(String, String)>) {
        self.add_with_fix(diagnostic, file, None);
    }

    fn add_with_fix(
        &mut self,
        diagnostic: Diagnostic,
        file: Option<(String, String)>,
        fix: Option<QuickFix>,
    ) {
        let (file, text) = match file {
            Some((file, text)) => (Some(file), text),
            None => (None, String::new()),
        };
        self.items.push(Item {
            diagnostic,
            file,
            text,
            fix,
        });
    }

    fn has_errors(&self) -> bool {
        self.items
            .iter()
            .any(|item| item.diagnostic.severity == Severity::Error)
    }

    fn errors(&self) -> Vec<Diagnostic> {
        self.items
            .iter()
            .filter(|item| item.diagnostic.severity == Severity::Error)
            .map(|item| item.diagnostic.clone())
            .collect()
    }

    fn infos(&self) -> Vec<DiagnosticInfo> {
        self.items
            .iter()
            .map(|item| {
                let mut info = describe_with(
                    &LineIndex::new(&item.text),
                    &item.diagnostic,
                    item.file.as_deref(),
                );
                info.help_topic
                    .get_or_insert_with(|| "ferro:programa".to_owned());
                info.fix = item.fix.clone();
                info
            })
            .collect()
    }
}

/// Caminho relativo à raiz do programa, com `/` também no Windows.
fn relative_name(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn resource_ref(programa: &Programa, project: &Project, decl: &ResourceDecl) -> ResourceRef {
    let kind = match decl.kind {
        ManifestResourceKind::Image => ResourceKind::Image,
        ManifestResourceKind::Sound => ResourceKind::Sound,
    };
    let path = project.dir.join(decl.path.replace('\\', "/"));
    ResourceRef {
        path: relative_name(&programa.root, &path),
        kind,
    }
}

/// Valida um caminho do manifesto antes de qualquer leitura: componentes
/// normais, sem atalho em nenhum nível e dentro da raiz canonicalizada.
fn checked_path(root: &Path, base: &Path, value: &str) -> Result<PathBuf, String> {
    if value.is_empty() {
        return Err("o caminho está vazio".to_owned());
    }
    let normalized = value.replace('\\', "/");
    let relative = Path::new(&normalized);
    if normalized.as_bytes().get(1) == Some(&b':')
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(format!(
            "\"{value}\" não é relativo à pasta do projeto (sem `..` nem componente absoluto)"
        ));
    }
    let mut current = base.to_path_buf();
    for component in relative.components() {
        current.push(component.as_os_str());
        let metadata =
            fs::symlink_metadata(&current).map_err(|_| format!("\"{value}\" não existe"))?;
        if metadata.file_type().is_symlink() {
            return Err(format!("\"{value}\" contém um atalho simbólico"));
        }
    }
    let canonical =
        fs::canonicalize(&current).map_err(|_| format!("\"{value}\" não pôde ser resolvido"))?;
    if !canonical.starts_with(root) {
        return Err(format!("\"{value}\" sai da raiz do programa"));
    }
    Ok(canonical)
}

fn has_extension(path: &Path, kind: Kind) -> bool {
    path.extension().is_some_and(|ext| {
        ext.to_string_lossy()
            .eq_ignore_ascii_case(ferro_formatos::extension(kind))
    })
}

/// Itens que não entram por descoberta implícita. Manifestos, entradas e
/// recursos referenciados explicitamente são tratados à parte.
pub fn is_implicit_tree_excluded(name: &std::ffi::OsStr) -> bool {
    name.to_string_lossy().starts_with('.') || name == "target" || name == "dist"
}

/// Um manifesto regular marca uma fronteira de descoberta de fontes, mesmo
/// se seu nome começar com ponto. Atalhos não definem uma fronteira.
pub fn is_programa_manifest_entry(entry: &fs::DirEntry) -> bool {
    has_extension(&entry.path(), Kind::Programa)
        && entry.file_type().is_ok_and(|kind| kind.is_file())
}

fn project_start_span(text: &str) -> Span {
    match text.find("<Projeto") {
        Some(at) => Span::new(at as u32, (at + "<Projeto".len()).min(text.len()) as u32),
        None => Span::default(),
    }
}

/// Sugestão por distância de edição, com o mesmo limite de `ferro-tela`.
fn closest_key<'a>(word: &str, keys: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let limit = (word.chars().count() / 3).max(1);
    keys.map(|key| {
        (
            edit_distance(&word.to_lowercase(), &key.to_lowercase()),
            key,
        )
    })
    .filter(|(distance, _)| *distance <= limit)
    .min_by_key(|(distance, _)| *distance)
    .map(|(_, key)| key)
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut table = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in table.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in table[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            table[i][j] = (table[i - 1][j] + 1)
                .min(table[i][j - 1] + 1)
                .min(table[i - 1][j - 1] + cost);
        }
    }
    table[a.len()][b.len()]
}

pub(crate) fn help_topic(code: &str) -> Option<&'static str> {
    Some(match code {
        "programa.unknown-reference" | "programa.missing-reference" => "ferro:referencia",
        "programa.invalid-resource-path"
        | "programa.resource-read"
        | "projeto.invalid-resource-path"
        | "projeto.invalid-resource-type"
        | "projeto.duplicate-resource" => "ferro:constante-recurso",
        "programa.library-reference" | "programa.logic-multimedia" => "ferro:bibliotecas",
        code if code.starts_with("ferro.link-") => "ferro:bibliotecas",
        "design.missing-permission" => "ferro:projeto",
        code if code.starts_with("projeto.") => "ferro:projeto",
        "programa.builtin-key" => "ferro:projeto",
        code if code.starts_with("programa.") => "ferro:programa",
        _ => return None,
    })
}

/// Programa ligado e o texto de cada fonte, indexado pelo `SourceId` dos spans.
#[derive(Debug, Clone)]
pub struct AnalyzedPrograma {
    pub program: Program,
    /// `(arquivo relativo à raiz, texto)` de cada fonte.
    pub sources: BTreeMap<SourceId, (String, String)>,
}

/// Identifica os spans da marcação, fora dos IDs das fontes `.fer` do grafo.
pub const SCREEN_DESIGN_SOURCE_ID: SourceId = SourceId(u32::MAX);

/// Analisa cada fonte alcançável uma única vez e liga as bibliotecas em um
/// único `Program`. A ordem das bibliotecas é a ordem topológica do grafo.
pub fn analyze_programa_sources(programa: &Programa) -> Result<AnalyzedPrograma, Vec<Diagnostic>> {
    analyze_entry(programa, None)
}

/// Liga o code-behind da tela selecionada às bibliotecas alcançáveis.
pub fn analyze_programa_screen(
    programa: &Programa,
    design_path: &Path,
    design_source: &str,
) -> Result<AnalyzedPrograma, Vec<Diagnostic>> {
    let document = ferro_tela::parse(design_source).map_err(|mut error| {
        error.span.source = SCREEN_DESIGN_SOURCE_ID;
        vec![error]
    })?;
    let code_path = design_path.with_extension(ferro_formatos::extension(Kind::Source));
    let empty = SourceFile {
        id: SourceId(programa.sources.len() as u32),
        project: programa.initial.clone(),
        path: code_path.clone(),
        text: String::new(),
    };
    let code = programa
        .sources
        .iter()
        .find(|source| source.project == programa.initial && source.path == code_path)
        .unwrap_or(&empty);
    analyze_entry(programa, Some((code, design_source, &document)))
}

fn analyze_entry(
    programa: &Programa,
    screen: Option<(&SourceFile, &str, &ferro_tela::Document)>,
) -> Result<AnalyzedPrograma, Vec<Diagnostic>> {
    let reachable = reachable_projects(programa);
    let mut sources: Vec<&SourceFile> = programa
        .sources
        .iter()
        .filter(|source| reachable.contains(&source.project))
        .filter(|source| screen.is_none() || source.project != programa.initial)
        .collect();
    if let Some((code, _, _)) = screen {
        sources.push(code);
    }
    let namespaces = project_namespaces(programa, &reachable, &sources);
    let initial_kind = programa.initial_project().manifest.kind;

    let mut errors = Vec::new();
    let mut libraries: Vec<(String, Program)> = Vec::new();
    let mut main = None;
    for source in &sources {
        let code_behind = screen.filter(|_| source.project == programa.initial);
        let options = LowerOptions {
            source_id: source.id,
            require_entry: source.project == programa.initial
                && matches!(initial_kind, ProjectKind::Game | ProjectKind::Console),
            namespaces: namespaces.clone(),
            ..code_behind.map_or_else(LowerOptions::default, |(_, design, _)| {
                ferro_tela::codebehind::lower_options(design)
            })
        };
        match lower_with(&source.text, &options) {
            Ok(program) => {
                if let Some((_, _, document)) = code_behind {
                    let check = crate::designer::check_lowered_screen(
                        document,
                        Some((&source.text, &program)),
                    );
                    errors.extend(check.design.into_iter().map(|mut error| {
                        error.span.source = SCREEN_DESIGN_SOURCE_ID;
                        error
                    }));
                    errors.extend(check.code.into_iter().map(|mut error| {
                        error.span.source = source.id;
                        error
                    }));
                    main = Some(program);
                } else if source.project == programa.initial
                    && initial_kind != ProjectKind::Library
                    && has_entry(&source.text)
                {
                    if main.is_some() {
                        errors.push(Diagnostic::error(
                            "ferro.link-duplicate-symbol",
                            format!(
                                "O projeto `{}` declara `inicio()` mais de uma vez",
                                source.project
                            ),
                            program.span,
                        ));
                    } else {
                        main = Some(program);
                    }
                } else {
                    libraries.push((source.project.clone(), program));
                }
            }
            Err(diagnostics) => errors.extend(diagnostics.into_iter().map(|mut diagnostic| {
                // Até um erro no EOF (por exemplo, falta de `inicio`) é desta fonte.
                diagnostic.span.source = source.id;
                diagnostic
            })),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let main = main.unwrap_or_else(|| Program {
        record_types: Vec::new(),
        enum_types: Vec::new(),
        contracts: Vec::new(),
        contract_implementations: Vec::new(),
        bindings: Vec::new(),
        body: Vec::new(),
        functions: Vec::new(),
        span: Span::default(),
    });
    let program = ferro_hir::link(&libraries, main)?;
    let sources = sources
        .into_iter()
        .map(|source| {
            (
                source.id,
                (
                    relative_name(&programa.root, &source.path),
                    source.text.clone(),
                ),
            )
        })
        .collect();
    Ok(AnalyzedPrograma { program, sources })
}

/// Avisos de permissão do projeto inicial em qualquer fonte do programa.
/// A correção rápida sempre mira o `.projeto` inicial; o `file` aponta para a
/// fonte onde o serviço foi usado.
pub fn inspect_programa_sources(
    programa: &Programa,
    analyzed: &AnalyzedPrograma,
) -> Vec<DiagnosticInfo> {
    let permissions = &programa.initial_project().manifest.permissions;
    let mut diagnostics = Vec::new();
    for (file, text) in analyzed.sources.values() {
        let index = LineIndex::new(text);
        for (module, diagnostic) in crate::missing_permissions(text, permissions) {
            let mut info = describe_with(&index, &diagnostic, Some(file.as_str()));
            info.fix = Some(QuickFix::AddPermission { module });
            diagnostics.push(info);
        }
    }
    diagnostics
}

fn reachable_projects(programa: &Programa) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut stack = vec![programa.initial.clone()];
    while let Some(key) = stack.pop() {
        if !seen.insert(key.clone()) {
            continue;
        }
        if let Some(project) = programa.projects.get(&key) {
            for reference in &project.references {
                if programa.projects.contains_key(reference) {
                    stack.push(reference.clone());
                }
            }
        }
    }
    seen
}

fn project_namespaces(
    programa: &Programa,
    reachable: &BTreeSet<String>,
    sources: &[&SourceFile],
) -> Vec<Namespace> {
    // Em ordem de dependência: cada biblioteca é lida com os namespaces das
    // que vêm antes, para reconhecer os tipos importados delas.
    let mut namespaces: Vec<Namespace> = Vec::new();
    for key in programa.order.iter().filter(|key| {
        reachable.contains(*key)
            && programa
                .projects
                .get(*key)
                .is_some_and(|project| project.manifest.kind == ProjectKind::Library)
    }) {
        let mut functions: Vec<NamespaceFunction> = Vec::new();
        let mut types: Vec<NamespaceType> = Vec::new();
        // Os ids de tipo de cada arquivo ganham um deslocamento próprio: um
        // namespace junta os arquivos da biblioteca.
        let mut base = 0u32;
        for source in sources.iter().filter(|source| &source.project == key) {
            let options = LowerOptions {
                source_id: source.id,
                require_entry: false,
                namespaces: namespaces.clone(),
                ..LowerOptions::default()
            };
            let (file_functions, file_types) = declared_namespace(&source.text, &options);
            let shift = |ty: Type| match ty {
                Type::Record(id) => Type::Record(TypeId(id.0 + base)),
                Type::VectorRecord(id) => Type::VectorRecord(TypeId(id.0 + base)),
                Type::Enum(id) => Type::Enum(TypeId(id.0 + base)),
                Type::VectorEnum(id) => Type::VectorEnum(TypeId(id.0 + base)),
                other => other,
            };
            let next = file_types.iter().map(|ty| ty.id.0 + 1).max().unwrap_or(0);
            functions.extend(
                file_functions
                    .into_iter()
                    .map(|function| NamespaceFunction {
                        name: function.name,
                        parameters: function.parameters.into_iter().map(shift).collect(),
                        return_type: function.return_type.map(shift),
                    }),
            );
            types.extend(file_types.into_iter().map(|ty| {
                NamespaceType {
                    id: TypeId(ty.id.0 + base),
                    // Os tipos do próprio arquivo ganham o nome do projeto.
                    name: match ty.kind {
                        NamespaceTypeKind::Builtin(_) => ty.name,
                        _ if ty.name.contains('.') => ty.name,
                        _ => format!("{key}.{}", ty.name),
                    },
                    kind: match ty.kind {
                        NamespaceTypeKind::Record(fields) => NamespaceTypeKind::Record(
                            fields
                                .into_iter()
                                .map(|(name, ty)| (name, shift(ty)))
                                .collect(),
                        ),
                        NamespaceTypeKind::Enum(variants) => NamespaceTypeKind::Enum(
                            variants
                                .into_iter()
                                .map(|(name, payload)| {
                                    (name, payload.into_iter().map(shift).collect())
                                })
                                .collect(),
                        ),
                        NamespaceTypeKind::Builtin(builtin) => {
                            NamespaceTypeKind::Builtin(match builtin {
                                ferro_hir::BuiltinEnum::Option(inner) => {
                                    ferro_hir::BuiltinEnum::Option(shift(inner))
                                }
                                ferro_hir::BuiltinEnum::Result { ok, err } => {
                                    ferro_hir::BuiltinEnum::Result {
                                        ok: shift(ok),
                                        err: shift(err),
                                    }
                                }
                            })
                        }
                    },
                }
            }));
            base += next;
        }
        functions.sort_by(|a, b| a.name.cmp(&b.name));
        let project = &programa.projects[key];
        let constants = if project.manifest.purpose == Some(Purpose::Resources) {
            programa
                .resources_for(key)
                .iter()
                .map(|decl| {
                    let resource = resource_ref(programa, project, decl);
                    NamespaceConstant {
                        name: decl.name.clone(),
                        ty: Type::Resource(resource.kind),
                        resource: Some(resource),
                        value: None,
                    }
                })
                .collect()
        } else {
            Vec::new()
        };
        namespaces.push(Namespace {
            name: key.clone(),
            functions,
            constants,
            types,
        });
    }
    for key in programa.order.iter().filter(|key| reachable.contains(*key)) {
        let Some(project) = programa.projects.get(key) else {
            continue;
        };
        let scene_files: Vec<&SceneFile> = programa
            .scenes
            .iter()
            .filter(|scene| project_reaches(programa, key, &scene.project))
            .collect();
        if scene_files.is_empty() {
            continue;
        }
        for scene_file in scene_files {
            let scene_name = scene_file
                .path
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or(&scene_file.scene.name);
            let mut constants = Vec::new();
            let mut types = Vec::new();
            let mut next_type = namespaces
                .iter()
                .flat_map(|namespace| &namespace.types)
                .map(|ty| ty.id.0 + 1)
                .max()
                .unwrap_or(0);
            let owner = programa
                .projects
                .get(&scene_file.project)
                .unwrap_or(project);
            let mut list_groups: BTreeMap<String, Vec<&SceneObject>> = BTreeMap::new();
            for object in scene_file
                .scene
                .objects
                .iter()
                .filter(|object| object.list.is_some())
            {
                list_groups
                    .entry(object.list.clone().unwrap())
                    .or_default()
                    .push(object);
            }
            for object in scene_file
                .scene
                .objects
                .iter()
                .filter(|object| object.list.is_none())
            {
                let type_id = TypeId(next_type);
                next_type += 1;
                let fields = scene_object_fields(programa, owner, object);
                types.push(NamespaceType {
                    id: type_id,
                    name: format!("{key}.{scene_name}_{}", object.name),
                    kind: NamespaceTypeKind::Record(
                        fields
                            .iter()
                            .map(|(name, ty, _)| (name.clone(), *ty))
                            .collect(),
                    ),
                });
                constants.push(NamespaceConstant {
                    name: object.name.clone(),
                    ty: Type::Record(type_id),
                    resource: None,
                    value: Some(NamespaceValue::Record(
                        fields.into_iter().map(|(_, _, value)| value).collect(),
                    )),
                });
            }
            for (list_name, objects) in list_groups {
                let Some(first) = objects.first() else {
                    continue;
                };
                let fields = scene_object_fields(programa, owner, first);
                let mut list_fields = Vec::new();
                let mut list_values = Vec::new();
                for (field_index, (name, ty, _)) in fields.iter().enumerate() {
                    let values: Vec<_> = objects
                        .iter()
                        .filter_map(|object| {
                            scene_object_fields(programa, owner, object)
                                .get(field_index)
                                .map(|(_, _, value)| value.clone())
                        })
                        .collect();
                    let vector_ty = match ty {
                        Type::Real => Type::VectorReal,
                        Type::Integer => Type::VectorInteger,
                        Type::Boolean => Type::VectorBoolean,
                        Type::String => Type::VectorString,
                        _ => continue,
                    };
                    list_fields.push((name.clone(), vector_ty));
                    list_values.push(NamespaceValue::Vector(values));
                }
                let type_id = TypeId(next_type);
                next_type += 1;
                types.push(NamespaceType {
                    id: type_id,
                    name: format!("{key}.{scene_name}_{list_name}"),
                    kind: NamespaceTypeKind::Record(list_fields),
                });
                constants.push(NamespaceConstant {
                    name: list_name,
                    ty: Type::Record(type_id),
                    resource: None,
                    value: Some(NamespaceValue::Record(list_values)),
                });
            }
            namespaces.push(Namespace {
                name: scene_name.to_owned(),
                functions: Vec::new(),
                constants,
                types,
            });
        }
    }
    namespaces
}

fn project_reaches(programa: &Programa, from: &str, target: &str) -> bool {
    let mut pending = vec![from];
    let mut visited = BTreeSet::new();
    while let Some(key) = pending.pop() {
        if key == target {
            return true;
        }
        if !visited.insert(key) {
            continue;
        }
        if let Some(project) = programa.projects.get(key) {
            pending.extend(project.references.iter().map(String::as_str));
        }
    }
    false
}

fn scene_object_fields(
    programa: &Programa,
    project: &Project,
    object: &SceneObject,
) -> Vec<(String, Type, NamespaceValue)> {
    let mut fields = vec![
        (
            "x".into(),
            Type::Real,
            NamespaceValue::Real(object.x.to_bits()),
        ),
        (
            "y".into(),
            Type::Real,
            NamespaceValue::Real(object.y.to_bits()),
        ),
        (
            "largura".into(),
            Type::Real,
            NamespaceValue::Real(object.width.to_bits()),
        ),
        (
            "altura".into(),
            Type::Real,
            NamespaceValue::Real(object.height.to_bits()),
        ),
        (
            "rotacao".into(),
            Type::Real,
            NamespaceValue::Real(object.rotation.to_bits()),
        ),
        (
            "opacidade".into(),
            Type::Real,
            NamespaceValue::Real(object.opacity.to_bits()),
        ),
        (
            "camada".into(),
            Type::Integer,
            NamespaceValue::Integer(object.layer),
        ),
        (
            "visivel".into(),
            Type::Boolean,
            NamespaceValue::Boolean(object.visible),
        ),
    ];
    if let Some(resource_name) = &object.image
        && let Some((resource_project, decl)) =
            find_image_resource(programa, project, resource_name)
    {
        let resource = resource_ref(programa, resource_project, decl);
        fields.push((
            "imagem".into(),
            Type::Resource(ResourceKind::Image),
            NamespaceValue::Resource(resource),
        ));
    }
    if let Some(text) = &object.text {
        fields.push((
            "texto".into(),
            Type::String,
            NamespaceValue::String(text.clone()),
        ));
    }
    let mut properties: Vec<_> = object.properties.iter().collect();
    properties.sort_by(|left, right| left.name.cmp(&right.name));
    for property in properties {
        let value = match property.kind.as_str() {
            "inteiro" => property
                .value
                .parse::<i32>()
                .ok()
                .map(NamespaceValue::Integer),
            "real" => property
                .value
                .parse::<f64>()
                .ok()
                .map(|value| NamespaceValue::Real(value.to_bits())),
            "logico" => Some(NamespaceValue::Boolean(property.value == "verdadeiro")),
            "cadeia" => Some(NamespaceValue::String(property.value.clone())),
            _ => None,
        };
        if let Some(value) = value {
            let ty = match property.kind.as_str() {
                "inteiro" => Type::Integer,
                "real" => Type::Real,
                "logico" => Type::Boolean,
                "cadeia" => Type::String,
                _ => continue,
            };
            fields.push((property.name.clone(), ty, value));
        }
    }
    fields
}

fn find_image_resource<'a>(
    programa: &'a Programa,
    project: &'a Project,
    name: &str,
) -> Option<(&'a Project, &'a ResourceDecl)> {
    project
        .manifest
        .resources
        .iter()
        .find(|decl| decl.name == name && decl.kind == ManifestResourceKind::Image)
        .map(|decl| (project, decl))
        .or_else(|| {
            project
                .references
                .iter()
                .filter_map(|key| programa.projects.get(key))
                .find_map(|dependency| {
                    dependency
                        .manifest
                        .resources
                        .iter()
                        .find(|decl| decl.name == name && decl.kind == ManifestResourceKind::Image)
                        .map(|decl| (dependency, decl))
                })
        })
}
