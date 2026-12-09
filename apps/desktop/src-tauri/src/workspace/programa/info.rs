//! Serialização de informações do programa, projetos e namespaces para a IDE.

use super::super::*;
use super::manifest::{effective_initial, relative_name, start_path};
use super::session::ProgramaSession;
use ferro_projeto::project::{ProjectKind, Purpose};
use ferro_service::programa::Programa;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramaInfo {
    name: String,
    pub(in crate::workspace) initial: String,
    manifest_path: String,
    pub(in crate::workspace) projects: Vec<ProgramaInfoProject>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::workspace) struct ProgramaInfoProject {
    pub(in crate::workspace) key: String,
    display_name: String,
    kind: &'static str,
    purpose: Option<&'static str>,
    pub(in crate::workspace) references: Vec<String>,
    is_initial: bool,
    pub(in crate::workspace) closed: bool,
    folder: String,
    manifest_path: String,
    start_path: Option<String>,
    owned_paths: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    namespace: Option<ProgramaNamespace>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    scene_namespaces: Vec<ProgramaNamespace>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgramaNamespace {
    name: String,
    functions: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    function_signatures: BTreeMap<String, ProgramaFunctionSignature>,
    constants: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    members: BTreeMap<String, Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    purpose: Option<&'static str>,
}

#[derive(Serialize)]
struct ProgramaFunctionSignature {
    signature: String,
    description: String,
}

fn signature_type(ty: ferro_hir::Type, types: &[ferro_hir::NamespaceType]) -> String {
    use ferro_hir::Type;
    match ty {
        Type::Unit => "vazio".into(),
        Type::Integer => "inteiro".into(),
        Type::Real => "real".into(),
        Type::Boolean => "logico".into(),
        Type::String => "cadeia".into(),
        Type::Character => "caracter".into(),
        Type::VectorInteger => "vetor<inteiro>".into(),
        Type::VectorReal => "vetor<real>".into(),
        Type::VectorBoolean => "vetor<logico>".into(),
        Type::VectorString => "vetor<cadeia>".into(),
        Type::VectorCharacter => "vetor<caracter>".into(),
        Type::Resource(kind) => kind.type_label().into(),
        Type::VectorRecord(id) | Type::VectorEnum(id) => {
            let name = types
                .iter()
                .find(|item| item.id == id)
                .map_or("Tipo", |item| item.name.as_str());
            format!("vetor<{name}>")
        }
        Type::Record(id) | Type::Enum(id) => types
            .iter()
            .find(|item| item.id == id)
            .map_or("Tipo", |item| item.name.as_str())
            .to_owned(),
        Type::TypeParameter(index) => match index {
            0 => "T".into(),
            1 => "U".into(),
            _ => format!("T{index}"),
        },
    }
}

fn namespace_function_signature(
    function: &ferro_hir::NamespaceFunction,
    types: &[ferro_hir::NamespaceType],
) -> ProgramaFunctionSignature {
    let parameters = function
        .parameters
        .iter()
        .enumerate()
        .map(|(index, ty)| {
            let name = function
                .parameter_names
                .get(index)
                .map_or_else(|| format!("argumento{}", index + 1), Clone::clone);
            format!("{name}: {}", signature_type(*ty, types))
        })
        .collect::<Vec<_>>()
        .join(", ");
    let returns = function
        .return_type
        .filter(|ty| *ty != ferro_hir::Type::Unit)
        .map(|ty| format!(" -> {}", signature_type(ty, types)))
        .unwrap_or_default();
    ProgramaFunctionSignature {
        signature: format!("{}({parameters}){returns}", function.name),
        description: "Função declarada no namespace do projeto.".into(),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramaReferenceEdit {
    pub(in crate::workspace) info: ProgramaInfo,
    pub(in crate::workspace) source: String,
}

pub(super) fn info(path: &Path, programa: &Programa, session: &ProgramaSession) -> ProgramaInfo {
    let initial = effective_initial(programa, session);
    ProgramaInfo {
        name: programa.name.clone(),
        initial: initial.into(),
        manifest_path: relative_name(&programa.root, path),
        projects: programa
            .projects
            .values()
            .map(|project| {
                let kind = match project.manifest.kind {
                    ProjectKind::Desktop => "desktop",
                    ProjectKind::Game => "game",
                    ProjectKind::Library => "library",
                    ProjectKind::Console => "console",
                };
                let purpose = project.manifest.purpose.map(|purpose| match purpose {
                    Purpose::Logic => "logic",
                    Purpose::Resources => "resources",
                    Purpose::Game => "game",
                });
                ProgramaInfoProject {
                    key: project.key.clone(),
                    display_name: project.manifest.name.clone(),
                    kind,
                    purpose,
                    references: project.references.clone(),
                    is_initial: project.key == initial,
                    closed: session.closed.contains(&project.key),
                    folder: relative_name(&programa.root, &project.dir),
                    manifest_path: relative_name(&programa.root, &project.path),
                    start_path: start_path(project)
                        .map(|path| relative_name(&programa.root, &path)),
                    owned_paths: programa
                        .sources
                        .iter()
                        .filter(|source| source.project == project.key)
                        .map(|source| relative_name(&programa.root, &source.path))
                        .chain(
                            programa
                                .scenes
                                .iter()
                                .filter(|scene| scene.project == project.key)
                                .map(|scene| relative_name(&programa.root, &scene.path)),
                        )
                        .collect(),
                    namespace: programa.library_namespace(&project.key).map(|namespace| {
                        let function_signatures = namespace
                            .functions
                            .iter()
                            .map(|function| {
                                (
                                    function.name.clone(),
                                    namespace_function_signature(function, &namespace.types),
                                )
                            })
                            .collect();
                        let mut functions: Vec<_> = namespace
                            .functions
                            .into_iter()
                            .map(|function| function.name)
                            .collect();
                        functions.dedup();
                        ProgramaNamespace {
                            name: namespace.name,
                            functions,
                            function_signatures,
                            constants: namespace
                                .constants
                                .into_iter()
                                .map(|constant| constant.name)
                                .collect(),
                            members: BTreeMap::new(),
                            purpose: project.manifest.purpose.map(|purpose| match purpose {
                                Purpose::Logic => "logic",
                                Purpose::Resources => "resources",
                                Purpose::Game => "game",
                            }),
                        }
                    }),
                    scene_namespaces: programa
                        .scenes
                        .iter()
                        .filter(|scene| project_reaches(programa, &project.key, &scene.project))
                        .map(|scene| {
                            let mut members = BTreeMap::<String, Vec<String>>::new();
                            for object in &scene.scene.objects {
                                let member = object.list.as_ref().unwrap_or(&object.name).clone();
                                let fields = members.entry(member).or_default();
                                fields.extend(
                                    [
                                        "x",
                                        "y",
                                        "largura",
                                        "altura",
                                        "rotacao",
                                        "opacidade",
                                        "camada",
                                        "visivel",
                                    ]
                                    .into_iter()
                                    .map(str::to_owned),
                                );
                                if object.list.is_none() && object.image.is_some() {
                                    fields.push("imagem".to_owned());
                                }
                                if object.text.is_some() {
                                    fields.push("texto".to_owned());
                                }
                                fields.extend(
                                    object
                                        .properties
                                        .iter()
                                        .map(|property| property.name.clone()),
                                );
                            }
                            for fields in members.values_mut() {
                                fields.sort();
                                fields.dedup();
                            }
                            let mut constants: Vec<String> = scene
                                .scene
                                .objects
                                .iter()
                                .filter(|object| object.list.is_none())
                                .map(|object| object.name.clone())
                                .collect();
                            constants.extend(
                                scene
                                    .scene
                                    .objects
                                    .iter()
                                    .filter_map(|object| object.list.clone()),
                            );
                            constants.sort();
                            constants.dedup();
                            ProgramaNamespace {
                                name: scene
                                    .path
                                    .file_stem()
                                    .and_then(|name| name.to_str())
                                    .unwrap_or(&scene.scene.name)
                                    .to_owned(),
                                functions: Vec::new(),
                                function_signatures: BTreeMap::new(),
                                constants,
                                members,
                                purpose: None,
                            }
                        })
                        .collect(),
                }
            })
            .collect(),
    }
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

#[cfg(test)]
mod tests {
    use super::super::manifest::load_workspace_programa;
    use super::*;
    use std::fs;

    #[test]
    fn scene_namespace_exposes_record_fields_for_completion() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("Jogo")).unwrap();
        fs::write(
            root.path().join("demo.programa"),
            r#"<Programa Nome="Demo" Formato="1" ProjetoInicial="Jogo"><Projeto Nome="Jogo" Caminho="Jogo/jogo.projeto" /></Programa>"#,
        )
        .unwrap();
        fs::write(
            root.path().join("Jogo/jogo.projeto"),
            r#"<Projeto Nome="Jogo" Tipo="Jogo" Entrada="principal.fer"><Janela Titulo="Jogo" Largura="320" Altura="200" Fps="60" /></Projeto>"#,
        )
        .unwrap();
        fs::write(root.path().join("Jogo/principal.fer"), "funcao inicio() {}").unwrap();
        fs::write(
            root.path().join("Jogo/Fase1.cena"),
            r#"<Cena Nome="Fase1" Largura="320" Altura="200"><Objeto Nome="jogador" Tipo="Retangulo" X="1" Y="2" Largura="3" Altura="4"><Propriedade Nome="vida" Tipo="inteiro" Valor="3" /></Objeto><Objeto Nome="titulo" Tipo="Texto" Texto="Fase" X="1" Y="2" Largura="10" Altura="4" /></Cena>"#,
        )
        .unwrap();

        let (manifest, programa) = load_workspace_programa(root.path()).unwrap().unwrap();
        let serialized =
            serde_json::to_value(info(&manifest, &programa, &ProgramaSession::default())).unwrap();
        let fields = serialized["projects"][0]["sceneNamespaces"][0]["members"]["jogador"]
            .as_array()
            .unwrap();
        assert!(fields.iter().any(|field| field == "x"), "{fields:?}");
        assert!(fields.iter().any(|field| field == "vida"), "{fields:?}");
        let text_fields = serialized["projects"][0]["sceneNamespaces"][0]["members"]["titulo"]
            .as_array()
            .unwrap();
        assert!(
            text_fields.iter().any(|field| field == "texto"),
            "{text_fields:?}"
        );
    }
}
