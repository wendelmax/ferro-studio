use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ferro_formatos::Kind;
use ferro_frontend::{
    LowerOptions, Namespace, NamespaceConstant, NamespaceFunction, NamespaceType,
    NamespaceTypeKind, declared_namespace, has_entry, lower_with,
};
use ferro_hir::{Diagnostic, NamespaceValue, Program, ResourceKind, SourceId, Span, Type, TypeId};
use ferro_projeto::project::{
    ProjectKind, Purpose, ResourceDecl, ResourceKind as ManifestResourceKind,
};
use ferro_tela::scene::SceneObject;

use super::paths::{relative_name, resource_ref};
use super::{Programa, Project, SceneFile, SourceFile};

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

pub(super) fn project_namespaces(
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
                        parameter_names: function.parameter_names,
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
