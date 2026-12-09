//! Tradução de um `.design` para um componente [Slint](https://slint.dev)
//! (ADR 0018, seção 6, Fase 6). É o primeiro passo da exportação: o projeto
//! Cargo exportado usa este `.slint` como interface, e o code-behind vira Rust
//! ligado aos *callbacks*.
//!
//! - Posição livre vira `x`/`y`; `Pilha` vira `VerticalLayout` ou
//!   `HorizontalLayout`; `Grade` vira `GridLayout` com `row`/`col`; `Encaixe`
//!   vira uma cadeia desses layouts, como no canvas do designer.
//! - Cada controle nomeado ganha propriedades `in-out` na janela
//!   (`txtA-texto`, `btnOk-habilitado`...), que o adaptador gerado lê antes de
//!   chamar o handler e escreve depois.
//! - `{dados.campo}` vira um *binding* para a propriedade `dados`, uma
//!   `struct` com os campos do registro de `Dados`; nos controles de entrada,
//!   o vínculo é de mão dupla (`<=>`).
//! - Cada evento ligado vira um `callback` com o nome do handler.
//!
//! O texto gerado é determinístico. `<DadosExemplo>` não é exportado: os
//! exemplos são só do designer.

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::ast::{Document, Element};
use crate::codebehind::{FieldSource, FieldType, ScreenType, TypeDef};
use crate::schema;
use crate::value::{self, TextPart};

/// Tipo de um campo da `struct` de dados no Slint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DataType {
    Int,
    Float,
    Bool,
    String,
    /// Outra `struct`, pelo nome, com os campos dela.
    Struct(String, Vec<DataField>),
    /// Vetor (`[T]` no Slint).
    List(Box<DataType>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataField {
    pub name: String,
    pub ty: DataType,
}

/// O registro de `Dados` da tela, com os campos lidos do code-behind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataRecord {
    pub name: String,
    pub fields: Vec<DataField>,
}

const INDENT: &str = "    ";

/// Nome Slint de uma propriedade de controle: `txtA` + `texto_vazio` →
/// `txtA-texto-vazio` (o Slint trata `-` e `_` como iguais).
/// Os widgets padrão do Slint que a tradução usa.
const WIDGETS: &[&str] = &[
    "Button",
    "CheckBox",
    "ComboBox",
    "DatePickerPopup",
    "GroupBox",
    "LineEdit",
    "ProgressIndicator",
    "Slider",
    "SpinBox",
    "ScrollView",
    "Spinner",
    "StandardListView",
    "StandardTableView",
    "Switch",
    "TabWidget",
    "TextEdit",
    "TimePickerPopup",
];

/// Texto de menu sem o `_` da tecla de acesso (`_Arquivo` → `Arquivo`; `__`
/// é um sublinhado).
pub fn without_access_key(raw: &str) -> String {
    let mut out = String::new();
    let mut chars = raw.chars().peekable();
    let mut used = false;
    while let Some(c) = chars.next() {
        if c == '_' && chars.peek() == Some(&'_') {
            chars.next();
            out.push('_');
        } else if c == '_' && !used && chars.peek().is_some() {
            used = true;
        } else {
            out.push(c);
        }
    }
    out
}

/// Campos que o widget do Slint guarda como `float`, embora o Ferro os trate
/// como `inteiro`: os do `Slider`. O adaptador arredonda ao ler.
fn float_in_slint(tag: &str, field: &str) -> bool {
    tag == "Deslizante" && matches!(field, "valor" | "minimo" | "maximo")
}

fn control_property(control: &str, field: &str) -> String {
    format!("{control}-{}", field.replace('_', "-"))
}

/// Cadeia Slint. Chaves ficam como estão: no Slint, só `\{` abre uma
/// interpolação, e ela só é escrita pelos vínculos.
fn slint_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

fn data_type(ty: &DataType) -> String {
    match ty {
        DataType::Int => "int".into(),
        DataType::Float => "float".into(),
        DataType::Bool => "bool".into(),
        DataType::String => "string".into(),
        DataType::Struct(name, _) => name.clone(),
        DataType::List(inner) => format!("[{}]", data_type(inner)),
    }
}

fn field_type(ty: &FieldType) -> &'static str {
    match ty {
        FieldType::Integer => "int",
        FieldType::Bool => "bool",
        FieldType::TextList => "[string]",
        _ => "string",
    }
}

/// `struct`s Slint para o registro de `Dados` e os registros aninhados, das
/// mais internas para fora, sem repetição.
fn structs(fields: &[DataField], name: &str, out: &mut Vec<(String, String)>) {
    for field in fields {
        let mut ty = &field.ty;
        while let DataType::List(inner) = ty {
            ty = inner;
        }
        if let DataType::Struct(inner_name, inner_fields) = ty {
            structs(inner_fields, inner_name, out);
        }
    }
    if out.iter().any(|(existing, _)| existing == name) {
        return;
    }
    let mut text = format!("export struct {name} {{\n");
    for field in fields {
        let _ = writeln!(
            text,
            "{INDENT}{}: {},",
            field.name.replace('_', "-"),
            data_type(&field.ty)
        );
    }
    text.push('}');
    out.push((name.to_owned(), text));
}

/// Texto de um atributo como expressão Slint: literal, ou uma cadeia com os
/// vínculos interpolados (`"Olá, \{root.dados.nome}"`).
fn text_expression(raw: &str) -> String {
    let Ok(parts) = value::text_parts(raw, 0) else {
        return slint_string(raw);
    };
    let mut out = String::from("\"");
    for part in parts {
        match part {
            TextPart::Literal(text) => {
                let quoted = slint_string(&text);
                out.push_str(&quoted[1..quoted.len() - 1]);
            }
            TextPart::Binding { path, .. } => {
                let _ = write!(out, "\\{{root.{}}}", path.join(".").replace('_', "-"));
            }
        }
    }
    out.push('"');
    out
}

/// Caminho `root.dados.campo` de um atributo que é exatamente um vínculo.
fn single_binding(raw: &str) -> Option<String> {
    let parts = value::text_parts(raw, 0).ok()?;
    value::single_binding(&parts)
        .map(|(path, _)| format!("root.{}", path.join(".").replace('_', "-")))
}

struct Writer<'a> {
    out: String,
    screen: &'a ScreenType,
    callbacks: Vec<String>,
    /// Os botões de opção, com o id no Slint e o `Grupo` de cada um.
    radios: Vec<(*const Element, String, String)>,
    /// Os `MenuContexto` da janela, ligados ao controle do `Alvo`.
    menus: Vec<Element>,
    /// Seletores de data e hora sem nome, para dar id ao calendário.
    picker_count: usize,
    labels: HashMap<String, Vec<String>>,
}

/// Id Slint de cada `BotaoOpcao`: o `Nome`, ou um gerado (`opcao-1`), para
/// os outros do grupo poderem desmarcá-lo.
fn radio_ids(document: &Document) -> Vec<(*const Element, String, String)> {
    let mut unnamed = 0;
    document
        .descendants()
        .into_iter()
        .filter(|element| element.name.text == "BotaoOpcao")
        .map(|element| {
            let id = match element.control_name() {
                Some(name) => name.value.clone(),
                None => {
                    unnamed += 1;
                    format!("opcao-{unnamed}")
                }
            };
            let group = element
                .attribute("Grupo")
                .map(|a| a.value.clone())
                .unwrap_or_default();
            (element as *const Element, id, group)
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Parent {
    /// `Janela` ou `Painel`: posição por `x`/`y`.
    Free,
    /// `Pilha`, `Grade` ou um elo do `Encaixe`.
    Layout,
    Grid,
    /// Dentro do `ContextMenuArea` que embrulha o controle: ocupa a área toda,
    /// que já tem a posição e o tamanho dele.
    Fill,
}

impl Writer<'_> {
    fn line(&mut self, depth: usize, text: &str) {
        for _ in 0..depth {
            self.out.push_str(INDENT);
        }
        self.out.push_str(text);
        self.out.push('\n');
    }

    fn control_type(&self, tag: &str) -> Option<&TypeDef> {
        self.screen
            .controls
            .iter()
            .find(|control| control.name == tag)
    }

    /// Valor de uma propriedade do elemento: vínculo, ou a propriedade
    /// `in-out` do controle nomeado, ou o literal do atributo.
    fn property(&self, element: &Element, attribute: &str) -> Option<String> {
        let raw = element.attribute(attribute).map(|a| a.raw.as_str());
        if let Some(raw) = raw
            && value::text_parts(raw, 0).is_ok_and(|parts| value::has_binding(&parts))
        {
            return Some(text_expression(raw));
        }
        let name = element.control_name()?;
        let field = value::field_name(attribute);
        let exposed = self
            .control_type(&element.name.text)
            .is_some_and(|definition| definition.fields.iter().any(|f| f.name == field));
        exposed.then(|| format!("root.{}", control_property(&name.value, &field)))
    }

    fn callback(&mut self, element: &Element, attribute: &str, slint: &str, depth: usize) {
        if let Some(handler) = element
            .attribute(attribute)
            .map(|a| a.value.trim().to_owned())
            .filter(|h| !h.is_empty())
        {
            if !self.callbacks.contains(&handler) {
                self.callbacks.push(handler.clone());
            }
            self.push_line(depth, format!("{slint} => {{ root.{handler}(); }}"));
        }
    }

    fn push_line(&mut self, depth: usize, text: String) {
        self.line(depth, &text);
    }

    fn geometry(&mut self, element: &Element, parent: Parent, depth: usize) {
        let integer = |name: &str| {
            element
                .attribute(name)
                .and_then(|a| a.value.trim().parse::<i64>().ok())
        };
        let margin = element
            .attribute("Margem")
            .and_then(|a| value::thickness(&a.value))
            .map_or((0, 0), |t| (t.left, t.top));
        match parent {
            Parent::Free => {
                let named = element.control_name().is_some()
                    && schema::element(&element.name.text).is_some_and(|s| s.is_visual());
                for (attribute, slint, offset) in [("X", "x", margin.0), ("Y", "y", margin.1)] {
                    let field = slint;
                    if named && self.property(element, attribute).is_some() {
                        let name = &element.control_name().expect("nomeado").value;
                        let base = format!("root.{}", control_property(name, field));
                        let text = if offset == 0 {
                            format!("{slint}: {base} * 1px;")
                        } else {
                            format!("{slint}: ({base} + {offset}) * 1px;")
                        };
                        self.push_line(depth, text);
                    } else {
                        self.push_line(
                            depth,
                            format!("{slint}: {}px;", integer(attribute).unwrap_or(0) + offset),
                        );
                    }
                }
            }
            Parent::Grid => {
                if let Some(row) = integer("Linha") {
                    self.push_line(depth, format!("row: {row};"));
                }
                if let Some(col) = integer("Coluna") {
                    self.push_line(depth, format!("col: {col};"));
                }
            }
            Parent::Layout => {}
            Parent::Fill => {
                self.push_line(depth, "width: 100%;".into());
                self.push_line(depth, "height: 100%;".into());
                return;
            }
        }
        let sizes = schema::element(&element.name.text).map(|s| s.default_size);
        for (attribute, slint, default) in [
            ("Largura", "width", sizes.map(|s| s.0)),
            ("Altura", "height", sizes.map(|s| s.1)),
        ] {
            let field = if attribute == "Largura" {
                "largura"
            } else {
                "altura"
            };
            let has = element.attribute(attribute).is_some();
            if let Some(name) = element
                .control_name()
                .filter(|_| self.property(element, attribute).is_some())
            {
                if has || parent == Parent::Free {
                    self.push_line(
                        depth,
                        format!(
                            "{slint}: root.{} * 1px;",
                            control_property(&name.value, field)
                        ),
                    );
                }
            } else if let Some(value) = integer(attribute) {
                self.push_line(depth, format!("{slint}: {value}px;"));
            } else if parent == Parent::Free
                && let Some(default) = default.filter(|d| *d > 0)
            {
                self.push_line(depth, format!("{slint}: {default}px;"));
            }
        }
    }

    fn common(&mut self, element: &Element, depth: usize) {
        for (attribute, slint) in [("Visivel", "visible"), ("Habilitado", "enabled")] {
            if let Some(raw) = element.attribute(attribute).map(|a| a.raw.clone())
                && let Some(path) = single_binding(&raw)
            {
                self.push_line(depth, format!("{slint}: {path};"));
            } else if let Some(value) = self.property(element, attribute) {
                self.push_line(depth, format!("{slint}: {value};"));
            }
        }
        self.accessible_name(element, depth);
    }

    fn accessible_name(&mut self, element: &Element, depth: usize) {
        let explicit = element
            .attribute("Descricao")
            .and_then(|_| self.property(element, "Descricao"));
        let associated = element
            .control_name()
            .and_then(|name| self.labels.get(name.value.trim()))
            .map(|labels| labels.join(" + \" \" + "));
        if let Some(name) = explicit.or(associated) {
            self.push_line(depth, format!("accessible-label: {name};"));
        }
    }

    /// Valor de texto para o `Texto` (ou outro atributo de texto).
    fn text(&mut self, element: &Element, attribute: &str, slint: &str, depth: usize) {
        if let Some(value) = self.property(element, attribute) {
            self.push_line(depth, format!("{slint}: {value};"));
        } else if let Some(attribute) = element.attribute(attribute) {
            self.push_line(
                depth,
                format!("{slint}: {};", text_expression(&attribute.raw)),
            );
        }
    }

    /// Mão dupla: `{dados.campo}` vira `<=> root.dados.campo`; senão, a
    /// propriedade `in-out` do controle.
    fn two_way(&mut self, element: &Element, attribute: &str, slint: &str, depth: usize) {
        if let Some(raw) = element.attribute(attribute).map(|a| a.raw.clone())
            && let Some(path) = single_binding(&raw)
        {
            self.push_line(depth, format!("{slint} <=> {path};"));
        } else if let Some(name) = element.control_name() {
            let field = value::field_name(attribute);
            self.push_line(
                depth,
                format!(
                    "{slint} <=> root.{};",
                    control_property(&name.value, &field)
                ),
            );
        }
    }

    fn items(element: &Element) -> Vec<String> {
        element
            .elements()
            .filter(|child| child.name.text == schema::ITEM)
            .map(|item| {
                item.texts()
                    .map(|t| t.text.clone())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect()
    }

    fn element(&mut self, element: &Element, parent: Parent, depth: usize) {
        // Um controle com `MenuContexto` fica dentro de um `ContextMenuArea`
        // com a posição e o tamanho dele: nem todo widget aceita filhos.
        if parent != Parent::Fill && self.has_context_menu(element) {
            self.push_line(depth, "ContextMenuArea {".into());
            self.geometry(element, parent, depth + 1);
            self.context_menu(element, depth + 1);
            self.element(element, Parent::Fill, depth + 1);
            self.push_line(depth, "}".into());
            return;
        }
        let tag = element.name.text.as_str();
        let radio = self
            .radios
            .iter()
            .find(|(pointer, _, _)| std::ptr::eq(*pointer, element))
            .cloned();
        let id = match &radio {
            Some((_, id, _)) => format!("{id} := "),
            None => element
                .control_name()
                .map(|n| format!("{} := ", n.value))
                .unwrap_or_default(),
        };
        match tag {
            "Rotulo" => {
                self.push_line(depth, format!("{id}Text {{"));
                self.geometry(element, parent, depth + 1);
                self.text(element, "Texto", "text", depth + 1);
                self.push_line(depth + 1, "vertical-alignment: center;".into());
                self.common_visible_only(element, depth + 1);
            }
            "Botao" => {
                self.push_line(depth, format!("{id}Button {{"));
                self.geometry(element, parent, depth + 1);
                self.text(element, "Texto", "text", depth + 1);
                self.common(element, depth + 1);
                self.callback(element, "AoClicar", "clicked", depth + 1);
            }
            "CaixaTexto"
                if element
                    .attribute("Multilinha")
                    .is_some_and(|a| a.value.trim() == "verdadeiro") =>
            {
                self.push_line(depth, format!("{id}TextEdit {{"));
                self.geometry(element, parent, depth + 1);
                self.two_way(element, "Texto", "text", depth + 1);
                self.text(element, "TextoVazio", "placeholder-text", depth + 1);
                self.common(element, depth + 1);
                self.callback(element, "AoAlterar", "edited(text)", depth + 1);
            }
            "CaixaTexto" => {
                self.push_line(depth, format!("{id}LineEdit {{"));
                self.geometry(element, parent, depth + 1);
                self.two_way(element, "Texto", "text", depth + 1);
                self.text(element, "TextoVazio", "placeholder-text", depth + 1);
                if element
                    .attribute("Senha")
                    .is_some_and(|a| a.value.trim() == "verdadeiro")
                {
                    self.push_line(depth + 1, "input-type: password;".into());
                }
                self.common(element, depth + 1);
                self.callback(element, "AoAlterar", "edited(text)", depth + 1);
            }
            "CaixaSelecao" => {
                self.push_line(depth, format!("{id}CheckBox {{"));
                self.geometry(element, parent, depth + 1);
                self.text(element, "Texto", "text", depth + 1);
                self.two_way(element, "Marcado", "checked", depth + 1);
                self.common(element, depth + 1);
                self.callback(element, "AoAlterar", "toggled", depth + 1);
            }
            "BotaoOpcao" => {
                // O Slint não tem botão de opção nos widgets padrão: vira
                // CheckBox, e marcar um desmarca os outros do mesmo `Grupo`,
                // como na IDE.
                self.push_line(depth, format!("{id}CheckBox {{"));
                self.geometry(element, parent, depth + 1);
                self.text(element, "Texto", "text", depth + 1);
                self.two_way(element, "Marcado", "checked", depth + 1);
                self.common(element, depth + 1);
                let (_, own, group) = radio.expect("botão de opção registrado");
                let others: Vec<String> = self
                    .radios
                    .iter()
                    .filter(|(_, id, other)| *other == group && *id != own)
                    .map(|(_, id, _)| format!("{id}.checked = false;"))
                    .collect();
                let handler = element
                    .attribute("AoAlterar")
                    .map(|a| a.value.trim().to_owned())
                    .filter(|h| !h.is_empty());
                if let Some(handler) = &handler
                    && !self.callbacks.contains(handler)
                {
                    self.callbacks.push(handler.clone());
                }
                if !others.is_empty() || handler.is_some() {
                    self.push_line(depth + 1, "toggled => {".into());
                    if !others.is_empty() {
                        self.push_line(
                            depth + 2,
                            format!("if self.checked {{ {} }}", others.join(" ")),
                        );
                    }
                    if let Some(handler) = handler {
                        self.push_line(depth + 2, format!("root.{handler}();"));
                    }
                    self.push_line(depth + 1, "}".into());
                }
            }
            "Deslizante" | "CaixaNumero" => {
                let slider = tag == "Deslizante";
                let widget = if slider { "Slider" } else { "SpinBox" };
                self.push_line(depth, format!("{id}{widget} {{"));
                self.geometry(element, parent, depth + 1);
                self.number(element, "Minimo", "minimum", None, depth + 1);
                self.number(element, "Maximo", "maximum", Some(100), depth + 1);
                let handler = if slider {
                    "changed(value)"
                } else {
                    "edited(value)"
                };
                let bound = element
                    .attribute("Valor")
                    .and_then(|a| single_binding(&a.raw));
                match bound {
                    // O `Slider` guarda `float` e o campo dos dados é `inteiro`:
                    // sem `<=>` entre tipos diferentes, o valor vai e volta
                    // pelo evento.
                    Some(path) if slider => {
                        self.push_line(depth + 1, format!("value: {path};"));
                        self.common(element, depth + 1);
                        let call = element
                            .attribute("AoAlterar")
                            .map(|a| a.value.trim().to_owned())
                            .filter(|h| !h.is_empty());
                        if let Some(handler) = &call
                            && !self.callbacks.contains(handler)
                        {
                            self.callbacks.push(handler.clone());
                        }
                        let call = call.map(|h| format!(" root.{h}();")).unwrap_or_default();
                        self.push_line(
                            depth + 1,
                            format!("changed(value) => {{ {path} = value.round();{call} }}"),
                        );
                    }
                    _ => {
                        self.two_way(element, "Valor", "value", depth + 1);
                        self.common(element, depth + 1);
                        self.callback(element, "AoAlterar", handler, depth + 1);
                    }
                }
            }
            "Interruptor" => {
                self.push_line(depth, format!("{id}Switch {{"));
                self.geometry(element, parent, depth + 1);
                self.text(element, "Texto", "text", depth + 1);
                self.two_way(element, "Marcado", "checked", depth + 1);
                self.common(element, depth + 1);
                self.callback(element, "AoAlterar", "toggled", depth + 1);
            }
            "BarraProgresso" => {
                self.push_line(depth, format!("{id}ProgressIndicator {{"));
                self.geometry(element, parent, depth + 1);
                let value = self.number_expression(element, "Valor", 0);
                self.push_line(depth + 1, format!("progress: ({value}) / 100;"));
                if let Some(busy) = self.bool_expression(element, "Indeterminado") {
                    self.push_line(depth + 1, format!("indeterminate: {busy};"));
                }
                self.common_visible_only(element, depth + 1);
            }
            "IndicadorOcupado" => {
                self.push_line(depth, format!("{id}Spinner {{"));
                self.geometry(element, parent, depth + 1);
                let active = self
                    .bool_expression(element, "Ativo")
                    .unwrap_or_else(|| "false".into());
                self.push_line(depth + 1, format!("indeterminate: {active};"));
                self.common_visible_only(element, depth + 1);
            }
            "Grupo" => {
                // O GroupBox arruma os filhos numa grade: um retângulo dentro
                // dele mantém a posição livre por X e Y, como no designer.
                self.push_line(depth, format!("{id}GroupBox {{"));
                self.geometry(element, parent, depth + 1);
                self.text(element, "Titulo", "title", depth + 1);
                self.common_visible_only(element, depth + 1);
                self.push_line(depth + 1, "Rectangle {".into());
                self.children_free(element, depth + 2);
                self.push_line(depth + 1, "}".into());
            }
            "Tabela" => {
                self.push_line(depth, format!("{id}StandardTableView {{"));
                self.geometry(element, parent, depth + 1);
                let columns: Vec<String> = element
                    .attribute("Colunas")
                    .map(|a| {
                        a.value
                            .split(',')
                            .map(|title| format!("{{ title: {} }}", slint_string(title.trim())))
                            .collect()
                    })
                    .unwrap_or_default();
                self.push_line(depth + 1, format!("columns: [{}];", columns.join(", ")));
                self.table_rows(element, depth + 1);
                self.two_way(element, "Selecionado", "current-row", depth + 1);
                self.common(element, depth + 1);
                self.callback(
                    element,
                    "AoSelecionar",
                    "current-row-changed(index)",
                    depth + 1,
                );
            }
            "Abas" => {
                self.push_line(depth, format!("{id}TabWidget {{"));
                self.geometry(element, parent, depth + 1);
                self.two_way(element, "AbaAtual", "current-index", depth + 1);
                self.common_visible_only(element, depth + 1);
                if let Some(handler) = element
                    .attribute("AoSelecionar")
                    .map(|a| a.value.trim().to_owned())
                    .filter(|h| !h.is_empty())
                {
                    if !self.callbacks.contains(&handler) {
                        self.callbacks.push(handler.clone());
                    }
                    self.push_line(
                        depth + 1,
                        format!("changed current-index => {{ root.{handler}(); }}"),
                    );
                }
                for tab in element.elements().filter(|child| child.name.text == "Aba") {
                    self.push_line(depth + 1, "Tab {".into());
                    self.text(tab, "Titulo", "title", depth + 2);
                    // A página guarda a posição livre dos filhos, como o Painel.
                    self.push_line(depth + 2, "Rectangle {".into());
                    self.children_free(tab, depth + 3);
                    self.push_line(depth + 2, "}".into());
                    self.push_line(depth + 1, "}".into());
                }
            }
            "Rolagem" => {
                self.push_line(depth, format!("{id}ScrollView {{"));
                self.geometry(element, parent, depth + 1);
                for (attribute, slint) in [
                    ("LarguraConteudo", "content-width"),
                    ("AlturaConteudo", "content-height"),
                ] {
                    if let Some(size) = element
                        .attribute(attribute)
                        .and_then(|a| a.value.trim().parse::<i64>().ok())
                    {
                        self.push_line(depth + 1, format!("{slint}: {size}px;"));
                    }
                }
                self.common_visible_only(element, depth + 1);
                self.children_free(element, depth + 1);
            }
            "SeletorData" | "SeletorHora" => {
                self.picker(element, parent, depth, &id);
                return;
            }
            "Combo" => {
                self.push_line(depth, format!("{id}ComboBox {{"));
                self.geometry(element, parent, depth + 1);
                self.list_model(element, "model", false, depth + 1);
                self.two_way(element, "Selecionado", "current-index", depth + 1);
                self.common(element, depth + 1);
                self.callback(element, "AoSelecionar", "selected(value)", depth + 1);
            }
            "Lista" => {
                self.push_line(depth, format!("{id}StandardListView {{"));
                self.geometry(element, parent, depth + 1);
                self.list_model(element, "model", true, depth + 1);
                self.two_way(element, "Selecionado", "current-item", depth + 1);
                self.common(element, depth + 1);
                self.callback(
                    element,
                    "AoSelecionar",
                    "current-item-changed(index)",
                    depth + 1,
                );
            }
            "Imagem" => {
                self.push_line(depth, format!("{id}Image {{"));
                self.geometry(element, parent, depth + 1);
                if let Some(path) = element.attribute("Arquivo") {
                    self.push_line(
                        depth + 1,
                        format!("source: @image-url({});", slint_string(&path.value)),
                    );
                }
                self.common_visible_only(element, depth + 1);
            }
            "Painel" => {
                self.push_line(depth, format!("{id}Rectangle {{"));
                self.geometry(element, parent, depth + 1);
                if element
                    .attribute("Borda")
                    .is_some_and(|a| a.value.trim() == "verdadeiro")
                    || element.attribute("Titulo").is_some()
                {
                    self.push_line(depth + 1, "border-width: 1px;".into());
                    self.push_line(depth + 1, "border-color: #9ca3af;".into());
                    self.push_line(depth + 1, "border-radius: 4px;".into());
                }
                self.common_visible_only(element, depth + 1);
                self.children_free(element, depth + 1);
            }
            "Pilha" => {
                let horizontal = element
                    .attribute("Orientacao")
                    .is_some_and(|a| a.value.trim() == "Horizontal");
                self.push_line(
                    depth,
                    format!(
                        "{id}{} {{",
                        if horizontal {
                            "HorizontalLayout"
                        } else {
                            "VerticalLayout"
                        }
                    ),
                );
                self.geometry(element, parent, depth + 1);
                self.layout_spacing(element, depth + 1);
                self.common_visible_only(element, depth + 1);
                for child in visual_children(element) {
                    self.element(child, Parent::Layout, depth + 1);
                }
            }
            "Grade" => {
                self.push_line(depth, format!("{id}GridLayout {{"));
                self.geometry(element, parent, depth + 1);
                self.layout_spacing(element, depth + 1);
                self.common_visible_only(element, depth + 1);
                for child in visual_children(element) {
                    self.element(child, Parent::Grid, depth + 1);
                }
            }
            "Encaixe" => {
                self.push_line(depth, format!("{id}VerticalLayout {{"));
                self.geometry(element, parent, depth + 1);
                self.layout_spacing(element, depth + 1);
                self.common_visible_only(element, depth + 1);
                let children: Vec<&Element> = visual_children(element).collect();
                self.dock(&children, depth + 1);
            }
            _ => return,
        }
        self.push_line(depth, "}".into());
    }

    fn has_context_menu(&self, element: &Element) -> bool {
        element.control_name().is_some_and(|name| {
            self.menus.iter().any(|menu| {
                menu.attribute("Alvo")
                    .is_some_and(|a| a.value.trim() == name.value)
            })
        })
    }

    /// Os itens dos `MenuContexto` com `Alvo` neste controle, num `Menu` do
    /// `ContextMenuArea` que o embrulha.
    fn context_menu(&mut self, element: &Element, depth: usize) {
        let Some(name) = element.control_name().map(|n| n.value.clone()) else {
            return;
        };
        let menus: Vec<Element> = self
            .menus
            .iter()
            .filter(|menu| {
                menu.attribute("Alvo")
                    .is_some_and(|a| a.value.trim() == name)
            })
            .cloned()
            .collect();
        for menu in menus {
            self.push_line(depth, "Menu {".into());
            self.menu_items(&menu, depth + 1);
            self.push_line(depth, "}".into());
        }
    }

    /// Itens de um menu: `ItemMenu` com itens dentro vira `Menu` (submenu),
    /// sem itens vira `MenuItem`; `Separador` vira `MenuSeparator`.
    fn menu_items(&mut self, menu: &Element, depth: usize) {
        for item in menu.elements() {
            match item.name.text.as_str() {
                "Separador" => self.push_line(depth, "MenuSeparator {}".into()),
                "ItemMenu" => {
                    let submenu = item.elements().next().is_some();
                    self.push_line(
                        depth,
                        format!("{} {{", if submenu { "Menu" } else { "MenuItem" }),
                    );
                    self.menu_title(item, depth + 1);
                    if submenu {
                        self.menu_items(item, depth + 1);
                    } else {
                        if let Some(enabled) = self.bool_expression(item, "Habilitado") {
                            self.push_line(depth + 1, format!("enabled: {enabled};"));
                        }
                        self.callback(item, "AoClicar", "activated", depth + 1);
                    }
                    self.push_line(depth, "}".into());
                }
                _ => {}
            }
        }
    }

    fn menu_title(&mut self, item: &Element, depth: usize) {
        if let Some(value) = self.property(item, "Texto") {
            self.push_line(depth, format!("title: {value};"));
        } else if let Some(text) = item.attribute("Texto") {
            let raw = without_access_key(&text.raw);
            self.push_line(depth, format!("title: {};", text_expression(&raw)));
        }
    }

    /// A barra de menus, direto na janela.
    fn menu_bar(&mut self, root: &Element, depth: usize) {
        for bar in root.elements().filter(|e| e.name.text == "Menu") {
            self.push_line(depth, "MenuBar {".into());
            for item in bar.elements().filter(|e| e.name.text == "ItemMenu") {
                // Na barra, cada item é um menu que abre (mesmo sem subitens).
                self.push_line(depth + 1, "Menu {".into());
                self.menu_title(item, depth + 2);
                self.menu_items(item, depth + 2);
                self.push_line(depth + 1, "}".into());
            }
            self.push_line(depth, "}".into());
        }
    }

    /// Valor de um campo do seletor e, quando dá para escrever, o alvo da
    /// atribuição (o vínculo ou a propriedade do controle nomeado).
    fn picker_field(
        &self,
        element: &Element,
        attribute: &str,
        default: i64,
    ) -> (String, Option<String>) {
        let value = self.number_expression(element, attribute, default);
        let target = element
            .attribute(attribute)
            .and_then(|a| single_binding(&a.raw))
            .or_else(|| self.property(element, attribute));
        (value, target)
    }

    /// `SeletorData` e `SeletorHora`: o valor num campo só de leitura e um
    /// botão que abre o calendário (`DatePickerPopup`) ou o relógio
    /// (`TimePickerPopup`) do Slint.
    fn picker(&mut self, element: &Element, parent: Parent, depth: usize, id: &str) {
        let date = element.name.text == "SeletorData";
        self.picker_count += 1;
        let popup = match element.control_name() {
            Some(name) => format!("{}-escolha", name.value),
            None => format!("seletor-{}", self.picker_count),
        };
        let fields: Vec<(&str, &str, i64)> = if date {
            vec![
                ("Dia", "day", 1),
                ("Mes", "month", 1),
                ("Ano", "year", 2000),
            ]
        } else {
            vec![("Hora", "hour", 0), ("Minuto", "minute", 0)]
        };
        let values: Vec<(String, Option<String>, &str)> = fields
            .iter()
            .map(|(attribute, slint, default)| {
                let (value, target) = self.picker_field(element, attribute, *default);
                (value, target, *slint)
            })
            .collect();
        let pad = |value: &str| format!("({value} < 10 ? \"0\" : \"\") + \"\\{{{value}}}\"");
        let text = if date {
            format!(
                "{} + \"/\" + {} + \"/\\{{{}}}\"",
                pad(&values[0].0),
                pad(&values[1].0),
                values[2].0
            )
        } else {
            format!("{} + \":\" + {}", pad(&values[0].0), pad(&values[1].0))
        };
        self.push_line(depth, format!("{id}Rectangle {{"));
        self.geometry(element, parent, depth + 1);
        self.common_visible_only(element, depth + 1);
        self.push_line(depth + 1, "HorizontalLayout {".into());
        self.push_line(depth + 2, "spacing: 4px;".into());
        self.push_line(depth + 2, "LineEdit {".into());
        self.push_line(depth + 3, "read-only: true;".into());
        self.push_line(depth + 3, format!("text: {text};"));
        self.push_line(depth + 2, "}".into());
        self.push_line(depth + 2, "Button {".into());
        self.push_line(depth + 3, "text: \"...\";".into());
        self.push_line(depth + 3, "width: 32px;".into());
        self.push_line(depth + 3, format!("clicked => {{ {popup}.show(); }}"));
        self.common(element, depth + 3);
        self.push_line(depth + 2, "}".into());
        self.push_line(depth + 1, "}".into());
        let (widget, value_property) = if date {
            ("DatePickerPopup", "date")
        } else {
            ("TimePickerPopup", "time")
        };
        self.push_line(depth + 1, format!("{popup} := {widget} {{"));
        let initial: Vec<String> = values
            .iter()
            .map(|(value, _, slint)| format!("{slint}: {value}"))
            .collect();
        self.push_line(
            depth + 2,
            format!("{value_property}: {{ {} }};", initial.join(", ")),
        );
        let assignments: String = values
            .iter()
            .filter_map(|(_, target, slint)| {
                target
                    .as_ref()
                    .map(|t| format!(" {t} = escolhido.{slint};"))
            })
            .collect();
        let handler = element
            .attribute("AoAlterar")
            .map(|a| a.value.trim().to_owned())
            .filter(|h| !h.is_empty());
        if let Some(handler) = &handler
            && !self.callbacks.contains(handler)
        {
            self.callbacks.push(handler.clone());
        }
        let call = handler.map(|h| format!(" root.{h}();")).unwrap_or_default();
        self.push_line(
            depth + 2,
            format!("accepted(escolhido) => {{{assignments} {popup}.close();{call} }}"),
        );
        self.push_line(depth + 2, format!("canceled => {{ {popup}.close(); }}"));
        self.push_line(depth + 1, "}".into());
        self.push_line(depth, "}".into());
    }

    /// Expressão de um atributo inteiro: o vínculo, a propriedade do
    /// controle nomeado ou o literal; `default` quando não há nada.
    fn number_expression(&self, element: &Element, attribute: &str, default: i64) -> String {
        if let Some(raw) = element.attribute(attribute).map(|a| a.raw.clone())
            && let Some(path) = single_binding(&raw)
        {
            return path;
        }
        if let Some(value) = self.property(element, attribute) {
            return value;
        }
        element
            .attribute(attribute)
            .and_then(|a| a.value.trim().parse::<i64>().ok())
            .unwrap_or(default)
            .to_string()
    }

    /// Como [`Self::number_expression`], para `verdadeiro`/`falso`; `None`
    /// sem o atributo.
    fn bool_expression(&self, element: &Element, attribute: &str) -> Option<String> {
        let raw = element.attribute(attribute).map(|a| a.raw.clone());
        if let Some(path) = raw.as_deref().and_then(single_binding) {
            return Some(path);
        }
        // Num controle nomeado, o código pode mudar o valor: vale a propriedade.
        if let Some(value) = self.property(element, attribute) {
            return Some(value);
        }
        raw.map(|raw| (raw.trim() == "verdadeiro").to_string())
    }

    /// `minimum`/`maximum`: só escrito quando há atributo ou o padrão do
    /// Ferro difere do Slint.
    fn number(
        &mut self,
        element: &Element,
        attribute: &str,
        slint: &str,
        default: Option<i64>,
        depth: usize,
    ) {
        if element.attribute(attribute).is_some() || default.is_some() {
            let value = self.number_expression(element, attribute, default.unwrap_or(0));
            self.push_line(depth, format!("{slint}: {value};"));
        }
    }

    fn common_visible_only(&mut self, element: &Element, depth: usize) {
        if let Some(raw) = element.attribute("Visivel").map(|a| a.raw.clone())
            && let Some(path) = single_binding(&raw)
        {
            self.push_line(depth, format!("visible: {path};"));
        } else if let Some(value) = self.property(element, "Visivel") {
            self.push_line(depth, format!("visible: {value};"));
        }
        self.accessible_name(element, depth);
    }

    /// Itens de `Combo` (`[string]`) e `Lista` (`[StandardListViewItem]`,
    /// que o adaptador preenche a partir dos itens do controle).
    fn list_model(&mut self, element: &Element, slint: &str, list_view: bool, depth: usize) {
        if let Some(name) = element.control_name() {
            let field = if list_view { "itens-lista" } else { "itens" };
            self.push_line(
                depth,
                format!("{slint}: root.{};", control_property(&name.value, field)),
            );
            return;
        }
        let items: Vec<String> = Self::items(element)
            .iter()
            .map(|item| slint_string(item))
            .collect();
        let model = if list_view {
            items
                .iter()
                .map(|i| format!("{{ text: {i} }}"))
                .collect::<Vec<_>>()
                .join(", ")
        } else {
            items.join(", ")
        };
        self.push_line(depth, format!("{slint}: [{model}];"));
    }

    /// Linhas da `Tabela`: cada `<Item>` é uma linha, com as células
    /// separadas por `;`. Numa tabela nomeada, vêm da propriedade que o
    /// adaptador monta a partir de `itens`.
    fn table_rows(&mut self, element: &Element, depth: usize) {
        if let Some(name) = element.control_name() {
            self.push_line(
                depth,
                format!(
                    "rows: root.{};",
                    control_property(&name.value, "itens-tabela")
                ),
            );
            return;
        }
        let rows: Vec<String> = Self::items(element)
            .iter()
            .map(|row| {
                let cells: Vec<String> = row
                    .split(';')
                    .map(|cell| format!("{{ text: {} }}", slint_string(cell.trim())))
                    .collect();
                format!("[{}]", cells.join(", "))
            })
            .collect();
        self.push_line(depth, format!("rows: [{}];", rows.join(", ")));
    }

    fn layout_spacing(&mut self, element: &Element, depth: usize) {
        if let Some(spacing) = element
            .attribute("Espaco")
            .and_then(|a| a.value.trim().parse::<i64>().ok())
        {
            self.push_line(depth, format!("spacing: {spacing}px;"));
        }
        if let Some(padding) = element
            .attribute("Preenchimento")
            .and_then(|a| value::thickness(&a.value))
        {
            for (side, amount) in [
                ("left", padding.left),
                ("top", padding.top),
                ("right", padding.right),
                ("bottom", padding.bottom),
            ] {
                self.push_line(depth, format!("padding-{side}: {amount}px;"));
            }
        }
        if let Some(margin) = element
            .attribute("Margem")
            .and_then(|a| value::thickness(&a.value))
        {
            // Num layout, a margem do próprio layout vira preenchimento.
            if element.attribute("Preenchimento").is_none() {
                for (side, amount) in [
                    ("left", margin.left),
                    ("top", margin.top),
                    ("right", margin.right),
                    ("bottom", margin.bottom),
                ] {
                    self.push_line(depth, format!("padding-{side}: {amount}px;"));
                }
            }
        }
    }

    fn children_free(&mut self, element: &Element, depth: usize) {
        let children: Vec<&Element> = visual_children(element).collect();
        let fills = children.len() == 1
            && matches!(
                children[0].name.text.as_str(),
                "Pilha" | "Grade" | "Encaixe"
            );
        for child in children {
            self.element(
                child,
                if fills { Parent::Layout } else { Parent::Free },
                depth,
            );
        }
    }

    /// O `Encaixe` como cadeia de layouts: cada filho ocupa a borda dele e o
    /// último sem `Encaixar` preenche o resto.
    fn dock(&mut self, children: &[&Element], depth: usize) {
        let Some((first, rest)) = children.split_first() else {
            return;
        };
        let side = first
            .attribute("Encaixar")
            .map(|a| a.value.trim().to_owned());
        if side.is_none() && rest.is_empty() {
            self.element(first, Parent::Layout, depth);
            return;
        }
        let side = side.unwrap_or_else(|| "Esquerda".into());
        let (layout, child_first) = match side.as_str() {
            "Cima" => ("VerticalLayout", true),
            "Baixo" => ("VerticalLayout", false),
            "Direita" => ("HorizontalLayout", false),
            _ => ("HorizontalLayout", true),
        };
        self.push_line(depth, format!("{layout} {{"));
        if child_first {
            self.element(first, Parent::Layout, depth + 1);
            self.dock(rest, depth + 1);
        } else {
            self.dock(rest, depth + 1);
            self.element(first, Parent::Layout, depth + 1);
        }
        self.push_line(depth, "}".into());
    }

    fn timers(&mut self, root: &Element, depth: usize) {
        for timer in root.elements().filter(|e| e.name.text == "Temporizador") {
            let Some(name) = timer.control_name() else {
                continue;
            };
            let name = name.value.clone();
            self.push_line(depth, format!("{name} := Timer {{"));
            self.push_line(
                depth + 1,
                format!(
                    "interval: root.{} * 1ms;",
                    control_property(&name, "intervalo")
                ),
            );
            self.push_line(
                depth + 1,
                format!("running: root.{};", control_property(&name, "ativo")),
            );
            self.callback(timer, "AoDisparar", "triggered", depth + 1);
            self.push_line(depth, "}".into());
        }
    }
}

fn visual_children(element: &Element) -> impl Iterator<Item = &Element> {
    element
        .elements()
        .filter(|child| schema::element(&child.name.text).is_some_and(|s| s.is_visual()))
}

/// Valor inicial de uma propriedade de controle, a partir do atributo.
fn initial(element: &Element, field: &crate::codebehind::FieldDef) -> Option<String> {
    let FieldSource::Attribute(attribute) = field.source else {
        if field.source == FieldSource::Items {
            let items: Vec<String> = Writer::items(element)
                .iter()
                .map(|item| slint_string(item))
                .collect();
            return Some(format!("[{}]", items.join(", ")));
        }
        return None;
    };
    let raw = element
        .attribute(attribute)
        .map(|a| a.value.trim().to_owned());
    match (&field.ty, raw) {
        (_, Some(raw)) if raw.starts_with('{') => None,
        (FieldType::Integer, Some(raw)) => raw.parse::<i64>().ok().map(|n| n.to_string()),
        (FieldType::Integer, None) => match attribute {
            "Selecionado" => Some("-1".into()),
            "Maximo" => Some("100".into()),
            "Dia" | "Mes" => Some("1".into()),
            "Ano" => Some("2000".into()),
            "Largura" | "Altura" => schema::element(&element.name.text).map(|s| {
                (if attribute == "Largura" {
                    s.default_size.0
                } else {
                    s.default_size.1
                })
                .to_string()
            }),
            _ => None,
        },
        (FieldType::Bool, Some(raw)) => Some((raw == "verdadeiro").to_string()),
        (FieldType::Bool, None) => {
            matches!(attribute, "Visivel" | "Habilitado").then(|| "true".into())
        }
        (_, Some(_)) => {
            let raw = &element.attribute(attribute).expect("atributo").raw;
            // Menus não mostram a tecla de acesso: `_Limpar` vira `Limpar`.
            if element.name.text == "ItemMenu" && attribute == "Texto" {
                Some(text_expression(&without_access_key(raw)))
            } else {
                Some(text_expression(raw))
            }
        }
        _ => None,
    }
}

/// Uma propriedade da raiz do componente: um campo da janela ou de um
/// controle nomeado. O `.slint` a declara e o adaptador Rust a lê e escreve.
#[derive(Debug, Clone)]
struct Property {
    /// Nome no Slint (`txtA-texto`, `JanelaPrincipal-titulo`).
    slint: String,
    ty: FieldType,
    /// Expressão de um atributo vinculado (`out`, só lida); `None` é livre
    /// (`in-out`, com o valor inicial do `.design`).
    bound: Option<String>,
    initial: Option<String>,
    /// Guardado como `float` no Slint ([`float_in_slint`]).
    float: bool,
}

impl Property {
    /// Nome Rust do getter e do setter gerados pelo Slint, sem o prefixo.
    fn rust(&self) -> String {
        self.slint.replace('-', "_")
    }
}

fn property(owner: &str, element: &Element, field: &crate::codebehind::FieldDef) -> Property {
    let slint = control_property(owner, &field.name);
    let bound = match field.source {
        FieldSource::Attribute(attribute) => element
            .attribute(attribute)
            .filter(|a| value::text_parts(&a.raw, 0).is_ok_and(|p| value::has_binding(&p)))
            .map(|a| match field.ty {
                FieldType::Integer | FieldType::Bool => {
                    single_binding(&a.raw).unwrap_or_else(|| text_expression(&a.raw))
                }
                _ => text_expression(&a.raw),
            }),
        _ => None,
    };
    let initial = if bound.is_some() {
        None
    } else {
        initial(element, field)
    };
    Property {
        slint,
        ty: field.ty.clone(),
        bound,
        initial,
        float: float_in_slint(&element.name.text, &field.name),
    }
}

/// As propriedades da janela e dos controles nomeados, na ordem do registro
/// da janela.
fn properties(root: &Element, screen: &ScreenType) -> Vec<(Option<String>, Vec<Property>)> {
    let window = &screen.window.name;
    let mut out = Vec::new();
    let own: Vec<Property> = screen
        .window
        .fields
        .iter()
        .filter(|field| matches!(field.source, FieldSource::Attribute(_)))
        .map(|field| property(window, root, field))
        .collect();
    out.push((None, own));
    for field in &screen.window.fields {
        let (FieldSource::Control(path), FieldType::Named(tag)) = (&field.source, &field.ty) else {
            continue;
        };
        let (Some(element), Some(definition)) = (
            element_at(root, path),
            screen.controls.iter().find(|c| c.name == *tag),
        ) else {
            continue;
        };
        let fields = definition
            .fields
            .iter()
            .map(|control_field| property(&field.name, element, control_field))
            .collect();
        out.push((Some(field.name.clone()), fields));
    }
    out
}

/// Resultado da tradução de uma tela.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlintScreen {
    /// O componente `.slint`.
    pub slint: String,
    /// Os callbacks declarados (os handlers ligados), na ordem da tela.
    pub callbacks: Vec<String>,
    /// Handler do `AoAbrir` da janela, chamado antes de mostrar a janela.
    pub on_open: Option<String>,
    /// Arquivos de `Imagem`, relativos à pasta da tela, para copiar ao lado
    /// do `.slint`.
    pub images: Vec<String>,
    /// As `struct`s dos dados (nome e texto). Num projeto de várias telas elas
    /// vão para `dados.slint`, compartilhadas, e a tela só as importa.
    pub structs: Vec<(String, String)>,
}

/// Componente `.slint` da tela. `data` traz o registro de `Dados` com os tipos
/// lidos do code-behind; sem ele, a janela não tem a propriedade `dados`.
pub fn export(document: &Document, screen: &ScreenType, data: Option<&DataRecord>) -> String {
    export_screen(document, screen, data).slint
}

/// Como [`export`], com o que o adaptador Rust precisa saber.
pub fn export_screen(
    document: &Document,
    screen: &ScreenType,
    data: Option<&DataRecord>,
) -> SlintScreen {
    export_screen_with(document, screen, data, false)
}

/// Como [`export_screen`], para um projeto de várias telas (ADR 0018,
/// Emenda 5): as `struct`s dos dados não ficam no componente, que as importa
/// de `dados.slint`.
pub fn export_screen_in_project(
    document: &Document,
    screen: &ScreenType,
    data: Option<&DataRecord>,
) -> SlintScreen {
    export_screen_with(document, screen, data, true)
}

fn export_screen_with(
    document: &Document,
    screen: &ScreenType,
    data: Option<&DataRecord>,
    shared: bool,
) -> SlintScreen {
    let root = &document.root;
    let window = &screen.window.name;
    let mut header = format!(
        "// Gerado pelo Ferro Studio a partir de {window}.design. Para mudar a tela,\n// edite o .design no Ferro Studio e exporte de novo.\n\nimport {{ {} }} from \"std-widgets.slint\";\n",
        WIDGETS.join(", ")
    );
    let mut definitions = Vec::new();
    if let Some(data) = data {
        structs(&data.fields, &data.name, &mut definitions);
    }
    if shared {
        if !definitions.is_empty() {
            let names: Vec<&str> = definitions.iter().map(|(name, _)| name.as_str()).collect();
            let _ = writeln!(
                header,
                "import {{ {} }} from \"dados.slint\";",
                names.join(", ")
            );
        }
    } else {
        for (_, text) in &definitions {
            header.push('\n');
            header.push_str(text);
            header.push('\n');
        }
    }

    let mut writer = Writer {
        out: String::new(),
        screen,
        callbacks: Vec::new(),
        radios: radio_ids(document),
        menus: document
            .root
            .elements()
            .filter(|e| e.name.text == "MenuContexto")
            .cloned()
            .collect(),
        picker_count: 0,
        labels: {
            let mut labels = HashMap::<String, Vec<String>>::new();
            for element in document.descendants() {
                let (Some(target), Some(text)) =
                    (element.attribute("Para"), element.attribute("Texto"))
                else {
                    continue;
                };
                labels
                    .entry(target.value.trim().to_owned())
                    .or_default()
                    .push(text_expression(&text.raw));
            }
            labels
        },
    };
    writer.push_line(0, format!("export component {window} inherits Window {{"));
    if root.attribute("Titulo").is_some() {
        writer.push_line(
            1,
            format!("title: root.{};", control_property(window, "titulo")),
        );
    }
    let resizable = root
        .attribute("Redimensionavel")
        .is_some_and(|a| a.value.trim() == "verdadeiro");
    for (attribute, slint, field) in [
        ("Largura", "width", "largura"),
        ("Altura", "height", "altura"),
    ] {
        if root.attribute(attribute).is_some() {
            let slint = if resizable {
                format!("preferred-{slint}")
            } else {
                slint.to_owned()
            };
            writer.push_line(
                1,
                format!("{slint}: root.{} * 1px;", control_property(window, field)),
            );
        }
    }
    if let Some(data) = data {
        writer.push_line(1, format!("in-out property <{}> dados;", data.name));
    }

    // Propriedades da janela e dos controles nomeados, lidas e escritas pelo
    // adaptador; as vinculadas são só lidas.
    for (owner, fields) in properties(root, screen) {
        for property in &fields {
            let ty = if property.float {
                "float"
            } else {
                field_type(&property.ty)
            };
            let name = &property.slint;
            let text = match (&property.bound, &property.initial) {
                (Some(expression), _) => format!("out property <{ty}> {name}: {expression};"),
                (None, Some(value)) => format!("in-out property <{ty}> {name}: {value};"),
                (None, None) => format!("in-out property <{ty}> {name};"),
            };
            writer.push_line(1, text);
        }
        if let Some(owner) = &owner
            && fields
                .iter()
                .any(|p| p.slint == control_property(owner, "itens"))
            && control_tag(root, screen, owner) == Some("Lista")
        {
            writer.push_line(
                1,
                format!(
                    "in-out property <[StandardListViewItem]> {};",
                    control_property(owner, "itens-lista")
                ),
            );
        }
        if let Some(owner) = &owner
            && control_tag(root, screen, owner) == Some("Tabela")
        {
            writer.push_line(
                1,
                format!(
                    "in-out property <[[StandardListViewItem]]> {};",
                    control_property(owner, "itens-tabela")
                ),
            );
        }
    }

    let body_start = writer.out.len();
    writer.menu_bar(root, 1);
    writer.children_free(root, 1);
    writer.timers(root, 1);
    let body = writer.out.split_off(body_start);
    let on_open = root
        .attribute("AoAbrir")
        .map(|a| a.value.trim().to_owned())
        .filter(|h| !h.is_empty());
    let mut callbacks = writer.callbacks.clone();
    if let Some(handler) = &on_open
        && !callbacks.contains(handler)
    {
        callbacks.push(handler.clone());
    }
    for callback in &callbacks {
        writer.push_line(1, format!("callback {callback}();"));
    }
    writer.out.push('\n');
    writer.out.push_str(&body);
    writer.push_line(0, "}".into());

    header.push('\n');
    header.push_str(&writer.out);
    SlintScreen {
        slint: header,
        callbacks,
        on_open,
        images: screen_images(root),
        structs: definitions,
    }
}

fn control_tag<'a>(root: &'a Element, screen: &ScreenType, name: &str) -> Option<&'a str> {
    screen
        .window
        .fields
        .iter()
        .find_map(|field| match &field.source {
            FieldSource::Control(path) if field.name == name => {
                element_at(root, path).map(|element| element.name.text.as_str())
            }
            _ => None,
        })
}

/// Arquivos de imagem declarados na árvore da tela.
pub fn screen_images(element: &Element) -> Vec<String> {
    let mut images = Vec::new();
    collect_images(element, &mut images);
    images
}

fn collect_images(element: &Element, out: &mut Vec<String>) {
    for child in element.elements() {
        if child.name.text == "Imagem"
            && let Some(path) = child
                .attribute("Arquivo")
                .map(|a| a.value.trim().to_owned())
            && !path.is_empty()
            && !out.contains(&path)
        {
            out.push(path);
        }
        collect_images(child, out);
    }
}

fn element_at<'a>(root: &'a Element, path: &[usize]) -> Option<&'a Element> {
    let mut element = root;
    for &index in path {
        element = element.elements().nth(index)?;
    }
    Some(element)
}

/// Valor de um campo de controle lido da UI (`ui.get_x()`), no tipo Rust do
/// código exportado.
fn read_control(property: &Property) -> String {
    let get = format!("ui.get_{}()", property.rust());
    if property.float {
        return format!("({get}.round() as i32)");
    }
    match property.ty {
        FieldType::Integer | FieldType::Bool => get,
        FieldType::TextList => format!("{get}.iter().map(|item| item.to_string()).collect()"),
        _ => format!("{get}.to_string()"),
    }
}

/// `ui.set_x(...)` a partir do campo `value` do código exportado.
fn write_control(property: &Property, value: &str) -> String {
    let set = format!("ui.set_{}", property.rust());
    if property.float {
        return format!("{set}({value} as f32);");
    }
    match property.ty {
        FieldType::Integer | FieldType::Bool => format!("{set}({value});"),
        FieldType::TextList => format!(
            "{set}(slint::ModelRc::new(slint::VecModel::from({value}.iter().map(|item| slint::SharedString::from(item.as_str())).collect::<Vec<_>>())));"
        ),
        _ => format!("{set}(slint::SharedString::from({value}.as_str()));"),
    }
}

/// Converte `value` (um valor do Slint) para o tipo Rust do código exportado.
fn data_in(value: &str, ty: &DataType) -> String {
    match ty {
        DataType::Int | DataType::Bool => value.to_owned(),
        DataType::Float => format!("({value} as f64)"),
        DataType::String => format!("{value}.to_string()"),
        DataType::Struct(name, _) => format!("__de_slint_{name}(&{value})"),
        DataType::List(inner) => format!(
            "{value}.iter().map(|item| {}).collect()",
            data_in("item", inner)
        ),
    }
}

/// Converte `value` (do código exportado) para o tipo do Slint.
fn data_out(value: &str, ty: &DataType) -> String {
    match ty {
        DataType::Int | DataType::Bool => value.to_owned(),
        DataType::Float => format!("({value} as f32)"),
        DataType::String => format!("slint::SharedString::from({value}.as_str())"),
        DataType::Struct(name, _) => format!("__para_slint_{name}(&{value})"),
        DataType::List(inner) => format!(
            "slint::ModelRc::new(slint::VecModel::from({value}.iter().map(|item| {}).collect::<Vec<_>>()))",
            data_out("(*item)", inner)
        ),
    }
}

fn data_conversions(
    fields: &[DataField],
    name: &str,
    rust_name: &dyn Fn(&str) -> String,
    out: &mut String,
    done: &mut Vec<String>,
) {
    for field in fields {
        let mut ty = &field.ty;
        while let DataType::List(inner) = ty {
            ty = inner;
        }
        if let DataType::Struct(inner_name, inner_fields) = ty {
            data_conversions(inner_fields, inner_name, rust_name, out, done);
        }
    }
    if done.iter().any(|existing| existing == name) {
        return;
    }
    done.push(name.to_owned());
    let ferro = rust_name(name);
    let _ = writeln!(
        out,
        "\nfn __de_slint_{name}(value: &{name}) -> {ferro} {{\n{INDENT}{ferro} {{"
    );
    for field in fields {
        let slint = field.name.clone();
        let _ = writeln!(
            out,
            "{INDENT}{INDENT}{}: {},",
            rust_name(&field.name),
            data_in(&format!("value.{slint}"), &field.ty)
        );
    }
    let _ = writeln!(out, "{INDENT}}}\n}}");
    let _ = writeln!(
        out,
        "\nfn __para_slint_{name}(value: &{ferro}) -> {name} {{\n{INDENT}{name} {{"
    );
    for field in fields {
        let _ = writeln!(
            out,
            "{INDENT}{INDENT}{}: {},",
            field.name,
            data_out(&format!("value.{}", rust_name(&field.name)), &field.ty)
        );
    }
    let _ = writeln!(out, "{INDENT}}}\n}}");
}

/// Adaptador Rust entre o componente Slint e o code-behind exportado: lê a
/// janela da UI, chama o handler e escreve o resultado de volta, como a VM faz
/// na IDE. `rust_name` dá o nome que o gerador Rust usa para registros,
/// campos e funções FERRO. O texto inclui o `main`.
pub fn rust_adapter(
    document: &Document,
    screen: &ScreenType,
    data: Option<&DataRecord>,
    exported: &SlintScreen,
    rust_name: &dyn Fn(&str) -> String,
) -> String {
    let window = &screen.window.name;
    let mut out = String::from(
        "\n// Adaptador gerado pelo Ferro Studio: liga os callbacks do Slint às\n// funções da tela.\nslint::include_modules!();\n#[allow(unused_imports)]\nuse slint::Model as _;\n",
    );
    out.push_str(&adapter_core(document, screen, data, &[], rust_name));
    let _ = writeln!(
        out,
        "\nfn main() -> Result<(), slint::PlatformError> {{\n{INDENT}let ui = {window}::new()?;"
    );
    out.push_str(&list_init(document, screen));
    out.push_str(&callback_registrations(exported, rust_name, ""));
    if let Some(handler) = &exported.on_open {
        let _ = writeln!(out, "{INDENT}ui.invoke_{handler}();");
    }
    let _ = writeln!(out, "{INDENT}ui.run()\n}}");
    out
}

/// Conversões dos dados e as funções que leem e escrevem a janela.
fn adapter_core(
    document: &Document,
    screen: &ScreenType,
    data: Option<&DataRecord>,
    extra: &[DataRecord],
    rust_name: &dyn Fn(&str) -> String,
) -> String {
    let root = &document.root;
    let window = &screen.window.name;
    let ferro_window = rust_name(window);
    let groups = properties(root, screen);
    let mut out = String::new();
    let mut done = Vec::new();
    for record in data.into_iter().chain(extra) {
        data_conversions(&record.fields, &record.name, rust_name, &mut out, &mut done);
    }

    // ler: a janela como o code-behind a recebe.
    let _ = writeln!(
        out,
        "\nfn __ler_tela(ui: &{window}) -> {ferro_window} {{\n{INDENT}{ferro_window} {{"
    );
    let own = &groups[0].1;
    let mut own_index = 0;
    for field in &screen.window.fields {
        let name = rust_name(&field.name);
        match (&field.source, &field.ty) {
            (FieldSource::Attribute(_), _) => {
                let _ = writeln!(
                    out,
                    "{INDENT}{INDENT}{name}: {},",
                    read_control(&own[own_index])
                );
                own_index += 1;
            }
            (FieldSource::Control(_), FieldType::Named(tag)) => {
                let Some((_, fields)) = groups
                    .iter()
                    .find(|(o, _)| o.as_deref() == Some(&field.name))
                else {
                    continue;
                };
                let definition = screen.controls.iter().find(|c| c.name == *tag);
                let _ = writeln!(out, "{INDENT}{INDENT}{name}: {} {{", rust_name(tag));
                for (property, control_field) in fields
                    .iter()
                    .zip(definition.map(|d| d.fields.as_slice()).unwrap_or_default())
                {
                    let _ = writeln!(
                        out,
                        "{INDENT}{INDENT}{INDENT}{}: {},",
                        rust_name(&control_field.name),
                        read_control(property)
                    );
                }
                let _ = writeln!(out, "{INDENT}{INDENT}}},");
            }
            (FieldSource::Data, _) => {
                if let Some(data) = data {
                    let _ = writeln!(
                        out,
                        "{INDENT}{INDENT}{name}: __de_slint_{}(&ui.get_dados()),",
                        data.name
                    );
                }
            }
            _ => {}
        }
    }
    let _ = writeln!(out, "{INDENT}}}\n}}");

    // escrever: o resultado do handler de volta na UI.
    let _ = writeln!(
        out,
        "\nfn __escrever_tela(ui: &{window}, tela: &{ferro_window}) {{"
    );
    let mut own_index = 0;
    for field in &screen.window.fields {
        let name = rust_name(&field.name);
        match (&field.source, &field.ty) {
            (FieldSource::Attribute(_), _) => {
                let property = &own[own_index];
                own_index += 1;
                if property.bound.is_none() {
                    let _ = writeln!(
                        out,
                        "{INDENT}{}",
                        write_control(property, &format!("tela.{name}"))
                    );
                }
            }
            (FieldSource::Control(_), FieldType::Named(tag)) => {
                let Some((_, fields)) = groups
                    .iter()
                    .find(|(o, _)| o.as_deref() == Some(&field.name))
                else {
                    continue;
                };
                let definition = screen.controls.iter().find(|c| c.name == *tag);
                for (property, control_field) in fields
                    .iter()
                    .zip(definition.map(|d| d.fields.as_slice()).unwrap_or_default())
                {
                    if property.bound.is_some() {
                        continue;
                    }
                    let value = format!("tela.{name}.{}", rust_name(&control_field.name));
                    let _ = writeln!(out, "{INDENT}{}", write_control(property, &value));
                    if tag == "Tabela" && control_field.name == "itens" {
                        let _ = writeln!(
                            out,
                            "{INDENT}ui.set_{}({});",
                            control_property(&field.name, "itens-tabela").replace('-', "_"),
                            table_model(&value)
                        );
                    }
                    if tag == "Lista" && control_field.name == "itens" {
                        let _ = writeln!(
                            out,
                            "{INDENT}ui.set_{}(slint::ModelRc::new(slint::VecModel::from({value}.iter().map(|item| slint::StandardListViewItem::from(item.as_str())).collect::<Vec<_>>())));",
                            control_property(&field.name, "itens-lista").replace('-', "_")
                        );
                    }
                }
            }
            (FieldSource::Data, _) => {
                if let Some(data) = data {
                    let _ = writeln!(
                        out,
                        "{INDENT}ui.set_dados(__para_slint_{}(&tela.{name}));",
                        data.name
                    );
                }
            }
            _ => {}
        }
    }
    let _ = writeln!(out, "}}");

    out
}

/// As listas começam com os itens do `.design`.
/// O modelo de linhas da `Tabela` a partir de `itens` (`vetor<cadeia>`, com
/// as células separadas por `;`).
fn table_model(items: &str) -> String {
    format!(
        "slint::ModelRc::new(slint::VecModel::from({items}.iter().map(|linha| slint::ModelRc::new(slint::VecModel::from(linha.split(';').map(|celula| slint::StandardListViewItem::from(celula.trim())).collect::<Vec<_>>()))).collect::<Vec<_>>()))"
    )
}

fn list_init(document: &Document, screen: &ScreenType) -> String {
    let root = &document.root;
    let groups = properties(root, screen);
    let mut out = String::new();
    for (owner, fields) in &groups {
        if let Some(owner) = owner
            && control_tag(root, screen, owner) == Some("Tabela")
            && fields
                .iter()
                .any(|p| p.slint == control_property(owner, "itens"))
        {
            let items = format!(
                "ui.get_{}().iter().map(|item| item.to_string()).collect::<Vec<String>>()",
                control_property(owner, "itens").replace('-', "_")
            );
            let _ = writeln!(
                out,
                "{INDENT}ui.set_{}({});",
                control_property(owner, "itens-tabela").replace('-', "_"),
                table_model(&items)
            );
        }
        if let Some(owner) = owner
            && control_tag(root, screen, owner) == Some("Lista")
            && fields
                .iter()
                .any(|p| p.slint == control_property(owner, "itens"))
        {
            let _ = writeln!(
                out,
                "{INDENT}ui.set_{}(slint::ModelRc::new(slint::VecModel::from(ui.get_{}().iter().map(slint::StandardListViewItem::from).collect::<Vec<_>>())));",
                control_property(owner, "itens-lista").replace('-', "_"),
                control_property(owner, "itens").replace('-', "_"),
            );
        }
    }
    out
}

/// Cada callback chama a função da tela com a janela lida da UI e escreve o
/// resultado; `after` vem depois (os pedidos de `Telas`, num projeto).
fn callback_registrations(
    exported: &SlintScreen,
    rust_name: &dyn Fn(&str) -> String,
    after: &str,
) -> String {
    let mut out = String::new();
    for handler in &exported.callbacks {
        let function = rust_name(handler);
        let _ = writeln!(
            out,
            "{INDENT}let fraca = ui.as_weak();\n{INDENT}ui.on_{handler}(move || {{\n{INDENT}{INDENT}let Some(ui) = fraca.upgrade() else {{ return }};\n{INDENT}{INDENT}let tela = {function}(__ler_tela(&ui));\n{INDENT}{INDENT}__escrever_tela(&ui, &tela);{after}\n{INDENT}}});"
        );
    }
    out
}

/// Um `Telas.abrir` de uma tela, resolvido no projeto (ADR 0018, Emenda 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenOpenLink {
    /// A tela aberta.
    pub screen: String,
    /// O módulo Rust dela no projeto exportado (`crate::tela_EditarConta`).
    pub module: String,
    /// O registro entregue, que é o `Dados` da outra tela; viaja como a
    /// `struct` Slint dele, compartilhada pelas telas.
    pub data: Option<DataRecord>,
    /// A função de retorno.
    pub callback: Option<String>,
}

/// Módulo Rust de uma tela num projeto de várias telas: as conversões, a
/// leitura e a escrita da janela, os pedidos de `Telas` e `mostrar`, que abre
/// a janela com os dados entregues e guarda quem chamar quando ela fechar. O
/// módulo usa os itens da raiz (`use super::*`), onde ficam as interfaces
/// Slint e o `__ferro_telas`.
pub fn rust_screen_module(
    document: &Document,
    screen: &ScreenType,
    data: Option<&DataRecord>,
    exported: &SlintScreen,
    rust_name: &dyn Fn(&str) -> String,
    opens: &[ScreenOpenLink],
) -> String {
    let window = &screen.window.name;
    let mut extra: Vec<DataRecord> = Vec::new();
    for link in opens {
        if let Some(record) = &link.data
            && !extra.contains(record)
        {
            extra.push(record.clone());
        }
    }
    let mut out = adapter_core(document, screen, data, &extra, rust_name);
    let any = "Box<dyn std::any::Any>";

    let _ = writeln!(
        out,
        "\nthread_local! {{\n{INDENT}pub(crate) static __ABERTA: std::cell::RefCell<Option<({window}, Option<__ferro_telas::Retorno>)>> = const {{ std::cell::RefCell::new(None) }};\n}}"
    );

    // Pedidos de `Telas` feitos pela função que acabou de rodar.
    let _ = writeln!(
        out,
        "\nfn __atender(ui: &{window}) {{\n{INDENT}for pedido in __ferro_telas::tirar() {{\n{INDENT}{INDENT}match pedido {{\n{INDENT}{INDENT}{INDENT}__ferro_telas::Pedido::Abrir {{ tela, dados, retorno }} => {{\n{INDENT}{INDENT}{INDENT}{INDENT}let fraca = ui.as_weak();\n{INDENT}{INDENT}{INDENT}{INDENT}let ao_fechar = retorno.map(|nome| -> __ferro_telas::Retorno {{\n{INDENT}{INDENT}{INDENT}{INDENT}{INDENT}Box::new(move |resposta| {{\n{INDENT}{INDENT}{INDENT}{INDENT}{INDENT}{INDENT}if let Some(ui) = fraca.upgrade() {{\n{INDENT}{INDENT}{INDENT}{INDENT}{INDENT}{INDENT}{INDENT}__retorno(&ui, nome, resposta);\n{INDENT}{INDENT}{INDENT}{INDENT}{INDENT}{INDENT}}}\n{INDENT}{INDENT}{INDENT}{INDENT}{INDENT}}})\n{INDENT}{INDENT}{INDENT}{INDENT}}});\n{INDENT}{INDENT}{INDENT}{INDENT}let aberta: Result<(), slint::PlatformError> = match tela {{"
    );
    let mut seen: Vec<&str> = Vec::new();
    for link in opens {
        if seen.contains(&link.screen.as_str()) {
            continue;
        }
        seen.push(&link.screen);
        let dados = match &link.data {
            Some(record) => format!(
                "dados.and_then(|dados| dados.downcast::<{}>().ok()).map(|dados| Box::new(__para_slint_{}(&dados)) as {any})",
                rust_name(&record.name),
                record.name
            ),
            None => "None".to_owned(),
        };
        let _ = writeln!(
            out,
            "{INDENT}{INDENT}{INDENT}{INDENT}{INDENT}{:?} => {}::mostrar({dados}, ao_fechar),",
            link.screen, link.module
        );
    }
    let _ = writeln!(
        out,
        "{INDENT}{INDENT}{INDENT}{INDENT}{INDENT}_ => Ok(()),\n{INDENT}{INDENT}{INDENT}{INDENT}}};\n{INDENT}{INDENT}{INDENT}{INDENT}if let Err(erro) = aberta {{\n{INDENT}{INDENT}{INDENT}{INDENT}{INDENT}eprintln!(\"Não foi possível abrir a tela `{{tela}}`: {{erro}}\");\n{INDENT}{INDENT}{INDENT}{INDENT}}}\n{INDENT}{INDENT}{INDENT}}}\n{INDENT}{INDENT}{INDENT}__ferro_telas::Pedido::Fechar {{ concluir }} => __fechar(ui, concluir),\n{INDENT}{INDENT}}}\n{INDENT}}}\n}}"
    );

    // Fechar: `Telas.concluir` entrega os dados como a `struct` Slint.
    let answer = if data.is_some() {
        format!("Some(Box::new(ui.get_dados()) as {any})")
    } else {
        "None".to_owned()
    };
    let _ = writeln!(
        out,
        "\nfn __fechar(ui: &{window}, concluir: bool) {{\n{INDENT}let resposta = if concluir {{ {answer} }} else {{ None }};\n{INDENT}let aberta = __ABERTA.with(|aberta| aberta.borrow_mut().take());\n{INDENT}let _ = ui.hide();\n{INDENT}if let Some((_, Some(ao_fechar))) = aberta {{\n{INDENT}{INDENT}ao_fechar(resposta);\n{INDENT}}}\n}}"
    );

    // A tela aberta fechou: a função de retorno recebe a resposta.
    let _ = writeln!(
        out,
        "\nfn __retorno(ui: &{window}, nome: &str, resposta: Option<{any}>) {{\n{INDENT}match nome {{"
    );
    let mut seen: Vec<&str> = Vec::new();
    for link in opens {
        let Some(callback) = &link.callback else {
            continue;
        };
        if seen.contains(&callback.as_str()) {
            continue;
        }
        seen.push(callback);
        let resposta = match &link.data {
            Some(record) => format!(
                "resposta.and_then(|resposta| resposta.downcast::<{}>().ok()).map(|resposta| __de_slint_{}(&resposta))",
                record.name, record.name
            ),
            None => "None".to_owned(),
        };
        let _ = writeln!(
            out,
            "{INDENT}{INDENT}{callback:?} => {{\n{INDENT}{INDENT}{INDENT}let resposta = {resposta};\n{INDENT}{INDENT}{INDENT}let tela = {}(__ler_tela(ui), resposta);\n{INDENT}{INDENT}{INDENT}__escrever_tela(ui, &tela);\n{INDENT}{INDENT}{INDENT}__atender(ui);\n{INDENT}{INDENT}}}",
            rust_name(callback)
        );
    }
    let _ = writeln!(out, "{INDENT}{INDENT}_ => {{}}\n{INDENT}}}\n}}");

    // mostrar: os dados entregues entram antes do `AoAbrir`.
    let _ = writeln!(
        out,
        "\npub fn mostrar(dados: Option<{any}>, ao_fechar: Option<__ferro_telas::Retorno>) -> Result<(), slint::PlatformError> {{\n{INDENT}if __ABERTA.with(|aberta| aberta.borrow().is_some()) {{\n{INDENT}{INDENT}return Ok(());\n{INDENT}}}\n{INDENT}let ui = {window}::new()?;"
    );
    out.push_str(&list_init(document, screen));
    if let Some(data) = data {
        let _ = writeln!(
            out,
            "{INDENT}if let Some(dados) = dados.and_then(|dados| dados.downcast::<{}>().ok()) {{\n{INDENT}{INDENT}ui.set_dados(*dados);\n{INDENT}}}",
            data.name
        );
    }
    out.push_str(&callback_registrations(
        exported,
        rust_name,
        "\n        __atender(&ui);",
    ));
    let _ = writeln!(
        out,
        "{INDENT}let fraca = ui.as_weak();\n{INDENT}ui.window().on_close_requested(move || {{\n{INDENT}{INDENT}if let Some(ui) = fraca.upgrade() {{\n{INDENT}{INDENT}{INDENT}__fechar(&ui, false);\n{INDENT}{INDENT}}}\n{INDENT}{INDENT}slint::CloseRequestResponse::HideWindow\n{INDENT}}});\n{INDENT}__ABERTA.with(|aberta| *aberta.borrow_mut() = Some((ui.clone_strong(), ao_fechar)));"
    );
    if let Some(handler) = &exported.on_open {
        let _ = writeln!(out, "{INDENT}ui.invoke_{handler}();");
    }
    let _ = writeln!(out, "{INDENT}ui.show()\n}}");
    out
}

/// A fila dos pedidos de `Telas` no projeto exportado: o código traduzido
/// pede, e o adaptador da tela atende quando a função termina.
pub const TELAS_RUNTIME: &str = r#"
mod __ferro_telas {
    use std::any::Any;
    use std::cell::RefCell;

    /// Chamado quando a tela aberta fecha, com a resposta.
    pub type Retorno = Box<dyn FnOnce(Option<Box<dyn Any>>)>;

    pub enum Pedido {
        Abrir {
            tela: &'static str,
            dados: Option<Box<dyn Any>>,
            retorno: Option<&'static str>,
        },
        Fechar {
            concluir: bool,
        },
    }

    thread_local! {
        static PEDIDOS: RefCell<Vec<Pedido>> = const { RefCell::new(Vec::new()) };
    }

    pub fn abrir(tela: &'static str, dados: Option<Box<dyn Any>>, retorno: Option<&'static str>) {
        PEDIDOS.with(|pedidos| pedidos.borrow_mut().push(Pedido::Abrir { tela, dados, retorno }));
    }

    pub fn concluir() {
        PEDIDOS.with(|pedidos| pedidos.borrow_mut().push(Pedido::Fechar { concluir: true }));
    }

    pub fn fechar() {
        PEDIDOS.with(|pedidos| pedidos.borrow_mut().push(Pedido::Fechar { concluir: false }));
    }

    pub fn tirar() -> Vec<Pedido> {
        PEDIDOS.with(|pedidos| pedidos.take())
    }
}
"#;
