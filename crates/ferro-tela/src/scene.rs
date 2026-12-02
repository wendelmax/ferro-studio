//! Formato `.cena` de um projeto de jogo 2D.
//!
//! Uma cena agrupa dados tipados de objetos visuais; o editor e o carregador
//! de programas usam esta análise sem materializar código `.fer` no disco.

use std::collections::{BTreeMap, BTreeSet};

use ferro_hir::{Diagnostic, Span};

use crate::ast::{Document, Element, Node};

pub const FILE_EXTENSION: &str = "cena";

#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub objects: Vec<SceneObject>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneObject {
    pub name: String,
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub rotation: f64,
    pub opacity: f64,
    pub layer: i32,
    pub visible: bool,
    pub image: Option<String>,
    pub text: Option<String>,
    pub list: Option<String>,
    pub properties: Vec<SceneProperty>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneProperty {
    pub name: String,
    pub kind: String,
    pub value: String,
}

#[derive(Debug, Clone)]
pub struct SceneAnalysis {
    pub document: Option<Document>,
    pub scene: Option<Scene>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Analisa a cena e confere nomes de recursos declarados pelo projeto.
pub fn analyze_scene(source: &str, resources: Option<&[String]>) -> SceneAnalysis {
    let document = match crate::parse(source) {
        Ok(document) => document,
        Err(diagnostic) => {
            return SceneAnalysis {
                document: None,
                scene: None,
                diagnostics: vec![diagnostic],
            };
        }
    };
    let mut diagnostics = Vec::new();
    let root = &document.root;
    if root.name.text != "Cena" {
        diagnostics.push(Diagnostic::error(
            "scene.invalid-root",
            "A raiz de um .cena deve ser `<Cena>`",
            root.name.span,
        ));
    }
    check_attributes(
        root,
        &["Nome", "Largura", "Altura", "Formato"],
        &mut diagnostics,
    );
    let name = required_text(root, "Nome", &mut diagnostics);
    let width = required_u32(root, "Largura", &mut diagnostics);
    let height = required_u32(root, "Altura", &mut diagnostics);
    if let Some(version) = root.attribute("Formato") {
        if version.value != "1" {
            diagnostics.push(Diagnostic::error(
                "scene.invalid-version",
                "Atributo `Formato` aceita somente a versão `1`",
                version.value_span,
            ));
        }
    }

    let resource_names: Option<BTreeSet<&str>> =
        resources.map(|items| items.iter().map(String::as_str).collect());
    let mut object_names = BTreeSet::new();
    let mut objects = Vec::new();
    for child in &root.children {
        match child {
            Node::Element(element) if element.name.text == "Objeto" => {
                if let Some(object) = parse_object(
                    element,
                    width.unwrap_or(0),
                    height.unwrap_or(0),
                    resource_names.as_ref(),
                    &mut object_names,
                    &mut diagnostics,
                ) {
                    objects.push(object);
                }
            }
            Node::Element(element) => diagnostics.push(Diagnostic::error(
                "scene.invalid-child",
                format!(
                    "`<{}>` não é um elemento válido dentro de `<Cena>`",
                    element.name.text
                ),
                element.name.span,
            )),
            Node::Text(text) => diagnostics.push(Diagnostic::error(
                "scene.unexpected-text",
                "Uma cena contém objetos, não texto solto",
                text.span,
            )),
            Node::Comment(_) => {}
        }
    }
    validate_lists(&objects, &mut diagnostics);

    let scene = match (name, width, height) {
        (Some(name), Some(width), Some(height)) => Some(Scene {
            name,
            width,
            height,
            objects,
        }),
        _ => None,
    };
    SceneAnalysis {
        document: Some(document),
        scene,
        diagnostics,
    }
}

/// Devolve a marcação canônica de uma cena; erros de validação semântica não
/// impedem a formatação para que o editor possa preservar o trabalho em curso.
pub fn format_scene_source(source: &str) -> Result<String, Diagnostic> {
    crate::parse(source).map(|document| crate::format(&document))
}

fn parse_object(
    element: &Element,
    stage_width: u32,
    stage_height: u32,
    resources: Option<&BTreeSet<&str>>,
    object_names: &mut BTreeSet<String>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<SceneObject> {
    check_attributes(
        element,
        &[
            "Nome",
            "Tipo",
            "Recurso",
            "Texto",
            "Lista",
            "X",
            "Y",
            "Largura",
            "Altura",
            "Rotacao",
            "Opacidade",
            "Camada",
            "Visivel",
        ],
        diagnostics,
    );
    let name = required_text(element, "Nome", diagnostics)?;
    if !object_names.insert(name.clone()) {
        diagnostics.push(Diagnostic::error(
            "scene.duplicate-object",
            format!("O nome de objeto `{name}` aparece mais de uma vez na cena"),
            element
                .attribute("Nome")
                .map_or(element.name.span, |a| a.value_span),
        ));
    }
    let kind = required_text(element, "Tipo", diagnostics)?;
    if !["Imagem", "Retangulo", "Elipse", "Texto"].contains(&kind.as_str()) {
        diagnostics.push(Diagnostic::error(
            "scene.invalid-object-kind",
            format!("Tipo de objeto desconhecido: `{kind}`"),
            element
                .attribute("Tipo")
                .map_or(element.name.span, |a| a.value_span),
        ));
    }
    let image = element.attribute("Recurso").map(|a| a.value.clone());
    if kind == "Imagem" && image.is_none() && resources.is_some() {
        diagnostics.push(Diagnostic::error(
            "scene.missing-resource",
            "Um objeto `Imagem` precisa indicar `Recurso`",
            element.name.span,
        ));
    }
    if let Some(resource) = &image {
        if resources.is_some_and(|resources| !resources.contains(resource.as_str())) {
            diagnostics.push(Diagnostic::error(
                "scene.missing-resource",
                format!("O recurso de imagem `{resource}` não foi declarado no projeto"),
                element
                    .attribute("Recurso")
                    .map_or(element.name.span, |a| a.value_span),
            ));
        }
    }
    let x = required_number(element, "X", diagnostics)?;
    let y = required_number(element, "Y", diagnostics)?;
    let width = required_number(element, "Largura", diagnostics)?;
    let height = required_number(element, "Altura", diagnostics)?;
    let rotation = optional_number(element, "Rotacao", 0.0, diagnostics);
    let opacity = optional_number(element, "Opacidade", 1.0, diagnostics);
    if !(0.0..=1.0).contains(&opacity) {
        diagnostics.push(Diagnostic::error(
            "scene.invalid-opacity",
            "`Opacidade` deve estar entre `0` e `1`",
            element
                .attribute("Opacidade")
                .map_or(element.name.span, |a| a.value_span),
        ));
    }
    let layer = optional_i32(element, "Camada", 0, diagnostics);
    let visible = optional_bool(element, "Visivel", true, diagnostics);
    let list = element.attribute("Lista").map(|a| a.value.clone());
    let mut properties = Vec::new();
    let mut seen_properties = BTreeSet::new();
    for child in &element.children {
        match child {
            Node::Element(property) if property.name.text == "Propriedade" => {
                if let Some(property) = parse_property(property, &mut seen_properties, diagnostics)
                {
                    properties.push(property);
                }
            }
            Node::Element(other) => diagnostics.push(Diagnostic::error(
                "scene.invalid-object-child",
                format!("`<{}>` não é válido dentro de `<Objeto>`", other.name.text),
                other.name.span,
            )),
            Node::Text(text) => diagnostics.push(Diagnostic::error(
                "scene.unexpected-text",
                "Use `<Propriedade>` para declarar dados próprios do objeto",
                text.span,
            )),
            Node::Comment(_) => {}
        }
    }
    if x < 0.0
        || y < 0.0
        || x + width > f64::from(stage_width)
        || y + height > f64::from(stage_height)
    {
        diagnostics.push(Diagnostic::error(
            "scene.object-outside-stage",
            format!("O objeto `{name}` fica parcial ou totalmente fora do palco"),
            element.span,
        ));
    }
    Some(SceneObject {
        name,
        kind,
        x,
        y,
        width,
        height,
        rotation,
        opacity,
        layer,
        visible,
        image,
        text: element.attribute("Texto").map(|a| a.value.clone()),
        list,
        properties,
    })
}

fn parse_property(
    element: &Element,
    seen: &mut BTreeSet<String>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<SceneProperty> {
    check_attributes(element, &["Nome", "Tipo", "Valor"], diagnostics);
    let name = required_text(element, "Nome", diagnostics)?;
    if !seen.insert(name.clone()) {
        diagnostics.push(Diagnostic::error(
            "scene.duplicate-property",
            format!("A propriedade `{name}` aparece mais de uma vez no mesmo objeto"),
            element
                .attribute("Nome")
                .map_or(element.name.span, |a| a.value_span),
        ));
    }
    let kind = required_text(element, "Tipo", diagnostics)?;
    let value = required_text(element, "Valor", diagnostics)?;
    let valid = match kind.as_str() {
        "inteiro" => value.parse::<i32>().is_ok(),
        "real" => value.parse::<f64>().is_ok_and(f64::is_finite),
        "logico" => matches!(value.as_str(), "verdadeiro" | "falso"),
        "cadeia" => true,
        _ => {
            diagnostics.push(Diagnostic::error(
                "scene.invalid-property-type",
                format!("Tipo de propriedade desconhecido: `{kind}`"),
                element
                    .attribute("Tipo")
                    .map_or(element.name.span, |a| a.value_span),
            ));
            false
        }
    };
    if !valid {
        diagnostics.push(Diagnostic::error(
            "scene.invalid-property-value",
            format!("`{value}` não é um valor válido do tipo `{kind}`"),
            element
                .attribute("Valor")
                .map_or(element.name.span, |a| a.value_span),
        ));
    }
    Some(SceneProperty { name, kind, value })
}

fn validate_lists(objects: &[SceneObject], diagnostics: &mut Vec<Diagnostic>) {
    let mut groups: BTreeMap<&str, Vec<&SceneObject>> = BTreeMap::new();
    for object in objects {
        if let Some(list) = object.list.as_deref() {
            groups.entry(list).or_default().push(object);
        }
    }
    for (name, members) in groups {
        if members.len() < 2 {
            continue;
        }
        let shape = |member: &SceneObject| {
            let mut properties: Vec<_> = member
                .properties
                .iter()
                .map(|property| (property.name.clone(), property.kind.clone()))
                .collect();
            properties.sort();
            (
                member.kind.clone(),
                member.image.is_some(),
                member.text.is_some(),
                properties,
            )
        };
        if members
            .iter()
            .skip(1)
            .any(|member| shape(member) != shape(members[0]))
        {
            diagnostics.push(Diagnostic::error(
                "scene.inconsistent-list",
                format!("Os objetos da lista `{name}` precisam ter o mesmo tipo e esquema de propriedades"),
                Span::default(),
            ));
        }
    }
}

fn check_attributes(element: &Element, allowed: &[&str], diagnostics: &mut Vec<Diagnostic>) {
    for attribute in &element.attributes {
        if !allowed.contains(&attribute.name.text.as_str()) {
            diagnostics.push(Diagnostic::error(
                "scene.unknown-attribute",
                format!(
                    "Atributo `{}` não é válido em `<{}>`",
                    attribute.name.text, element.name.text
                ),
                attribute.name.span,
            ));
        }
    }
}

fn required_text(
    element: &Element,
    name: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<String> {
    match element.attribute(name) {
        Some(attribute) if !attribute.value.trim().is_empty() => Some(attribute.value.clone()),
        Some(attribute) => {
            diagnostics.push(Diagnostic::error(
                "scene.empty-attribute",
                format!("O atributo `{name}` não pode ficar vazio"),
                attribute.value_span,
            ));
            None
        }
        None => {
            diagnostics.push(Diagnostic::error(
                "scene.missing-attribute",
                format!(
                    "O elemento `<{}>` precisa do atributo `{name}`",
                    element.name.text
                ),
                element.name.span,
            ));
            None
        }
    }
}

fn required_u32(element: &Element, name: &str, diagnostics: &mut Vec<Diagnostic>) -> Option<u32> {
    let value = required_text(element, name, diagnostics)?;
    match value.parse::<u32>() {
        Ok(value) if value > 0 => Some(value),
        _ => {
            diagnostics.push(Diagnostic::error(
                "scene.invalid-dimension",
                format!("`{name}` precisa ser um inteiro positivo"),
                element
                    .attribute(name)
                    .map_or(element.name.span, |a| a.value_span),
            ));
            None
        }
    }
}

fn required_number(
    element: &Element,
    name: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<f64> {
    let value = required_text(element, name, diagnostics)?;
    parse_number(&value).or_else(|| {
        diagnostics.push(Diagnostic::error(
            "scene.invalid-number",
            format!("`{name}` precisa ser um número finito"),
            element
                .attribute(name)
                .map_or(element.name.span, |a| a.value_span),
        ));
        None
    })
}

fn optional_number(
    element: &Element,
    name: &str,
    default: f64,
    diagnostics: &mut Vec<Diagnostic>,
) -> f64 {
    let Some(attribute) = element.attribute(name) else {
        return default;
    };
    match parse_number(&attribute.value) {
        Some(value) => value,
        None => {
            diagnostics.push(Diagnostic::error(
                "scene.invalid-number",
                format!("`{name}` precisa ser um número finito"),
                attribute.value_span,
            ));
            default
        }
    }
}

fn optional_i32(
    element: &Element,
    name: &str,
    default: i32,
    diagnostics: &mut Vec<Diagnostic>,
) -> i32 {
    let Some(attribute) = element.attribute(name) else {
        return default;
    };
    match attribute.value.parse::<i32>() {
        Ok(value) => value,
        Err(_) => {
            diagnostics.push(Diagnostic::error(
                "scene.invalid-layer",
                "`Camada` precisa ser um inteiro",
                attribute.value_span,
            ));
            default
        }
    }
}

fn optional_bool(
    element: &Element,
    name: &str,
    default: bool,
    diagnostics: &mut Vec<Diagnostic>,
) -> bool {
    let Some(attribute) = element.attribute(name) else {
        return default;
    };
    match attribute.value.as_str() {
        "verdadeiro" => true,
        "falso" => false,
        _ => {
            diagnostics.push(Diagnostic::error(
                "scene.invalid-boolean",
                "`Visivel` aceita `verdadeiro` ou `falso`",
                attribute.value_span,
            ));
            default
        }
    }
}

fn parse_number(value: &str) -> Option<f64> {
    value.parse::<f64>().ok().filter(|value| value.is_finite())
}
