mod constants;
mod expr;
mod items;
mod stdlib;
mod stmt;

use std::collections::HashMap;

use ferro_hir as hir;
use ferro_hir::{Diagnostic, SourceId, Span};

use crate::lexer::{Kind, Token};
use constants::*;

pub(super) struct Parser {
    tokens: Vec<Token>,
    source: String,
    source_id: SourceId,
    cursor: usize,
    invalid_items: Vec<(usize, usize)>,
    diagnostics: Vec<Diagnostic>,
    function_has_syntax_error: bool,
    bindings: Vec<hir::Binding>,
    scopes: Vec<HashMap<String, Symbol>>,
    loop_depth: usize,
    signatures: HashMap<String, FunctionSignature>,
    next_function_id: u32,
    current_generic_parameters: Vec<hir::GenericParameter>,
    return_type: Option<hir::Type>,
    in_function: bool,
    record_types: Vec<hir::RecordDef>,
    record_ids: HashMap<String, hir::TypeId>,
    enum_types: Vec<hir::EnumDef>,
    enum_ids: HashMap<String, hir::TypeId>,
    contracts: Vec<hir::ContractDef>,
    contract_implementations: Vec<hir::ContractImplementation>,
    builtin_enums: HashMap<hir::BuiltinEnum, hir::TypeId>,
    declared_types: HashMap<String, hir::TypeId>,
    next_type_id: u32,
    external_records: Vec<crate::lower::ExternalRecord>,
    namespaces: Vec<crate::lower::Namespace>,
    /// Tipo de um namespace (projeto, id na biblioteca) → id neste arquivo.
    namespace_type_ids: HashMap<(String, u32), hir::TypeId>,
    namespace_types_registered: bool,
    require_entry: bool,
    /// Avisos que não impedem o programa de rodar.
    warnings: Vec<Diagnostic>,
}

#[derive(Clone)]
struct FunctionParameter {
    name: String,
    ty: hir::Type,
    mutable: bool,
    span: Span,
}

#[derive(Clone)]
struct FunctionSignature {
    id: Option<hir::FunctionId>,
    parameters: Vec<FunctionParameter>,
    return_type: Option<hir::Type>,
    generic_parameters: Vec<hir::GenericParameter>,
}

#[derive(Clone, Copy)]
struct Symbol {
    id: hir::BindingId,
    ty: hir::Type,
    mutability: hir::Mutability,
}

impl Parser {
    /// Construtor da fonte única, mantido para chamadores internos existentes.
    #[allow(dead_code)]
    pub(super) fn new(tokens: Vec<Token>, source: String) -> Self {
        Self::new_in(tokens, source, SourceId::DEFAULT)
    }

    pub(super) fn new_in(tokens: Vec<Token>, source: String, source_id: SourceId) -> Self {
        Self {
            tokens,
            source,
            source_id,
            cursor: 0,
            invalid_items: Vec::new(),
            diagnostics: Vec::new(),
            function_has_syntax_error: false,
            bindings: vec![],
            scopes: vec![HashMap::new()],
            loop_depth: 0,
            signatures: HashMap::new(),
            next_function_id: 0,
            current_generic_parameters: Vec::new(),
            return_type: None,
            in_function: false,
            record_types: vec![],
            record_ids: HashMap::new(),
            enum_types: vec![],
            enum_ids: HashMap::new(),
            contracts: vec![],
            contract_implementations: vec![],
            builtin_enums: HashMap::new(),
            declared_types: HashMap::new(),
            next_type_id: 0,
            external_records: Vec::new(),
            namespaces: Vec::new(),
            namespace_type_ids: HashMap::new(),
            namespace_types_registered: false,
            require_entry: true,
            warnings: Vec::new(),
        }
    }

    pub(super) fn with_options(mut self, options: &crate::lower::LowerOptions) -> Self {
        self.external_records = options.records.clone();
        self.namespaces = options.namespaces.clone();
        self.require_entry = options.require_entry;
        self.merge_qualified_type_names();
        self
    }

    /// `Regras . Famosa`, quando `Regras` é um projeto que exporta o tipo
    /// `Famosa`, vira um só identificador `Regras.Famosa`: o nome com que o
    /// tipo importado é registrado. Anotações, literais de registro,
    /// construtores de enum e padrões do `escolha` usam o nome sem mudança.
    fn merge_qualified_type_names(&mut self) {
        let names: std::collections::HashSet<String> = self
            .namespaces
            .iter()
            .flat_map(|namespace| namespace.types.iter())
            .filter(|ty| !matches!(ty.kind, hir::NamespaceTypeKind::Builtin(_)))
            .map(|ty| ty.name.clone())
            .collect();
        if names.is_empty() {
            return;
        }
        let mut merged = Vec::with_capacity(self.tokens.len());
        let mut index = 0;
        while index < self.tokens.len() {
            if let (Some(first), Some(dot), Some(second)) = (
                self.tokens.get(index),
                self.tokens.get(index + 1),
                self.tokens.get(index + 2),
            ) && let (Kind::Ident(project), Kind::Dot, Kind::Ident(member)) =
                (&first.kind, &dot.kind, &second.kind)
                && !matches!(
                    merged.last(),
                    Some(Token {
                        kind: Kind::Dot,
                        ..
                    })
                )
            {
                let name = format!("{project}.{member}");
                if names.contains(&name) {
                    merged.push(Token {
                        kind: Kind::Ident(name),
                        span: first.span.join(second.span),
                    });
                    index += 3;
                    continue;
                }
            }
            merged.push(self.tokens[index].clone());
            index += 1;
        }
        self.tokens = merged;
    }

    /// Um tipo de uma assinatura ou campo do namespace `project`, com o id
    /// da biblioteca, trocado pelo id do tipo importado neste arquivo.
    pub(super) fn namespace_type(&self, project: &str, ty: hir::Type) -> hir::Type {
        let map = |id: hir::TypeId| {
            self.namespace_type_ids
                .get(&(project.to_owned(), id.0))
                .copied()
                .unwrap_or(id)
        };
        match ty {
            hir::Type::Record(id) => hir::Type::Record(map(id)),
            hir::Type::VectorRecord(id) => hir::Type::VectorRecord(map(id)),
            hir::Type::Enum(id) => hir::Type::Enum(map(id)),
            hir::Type::VectorEnum(id) => hir::Type::VectorEnum(map(id)),
            other => other,
        }
    }

    /// Assinaturas exportadas por um arquivo, sem avaliar os corpos. Usado
    /// pelo carregador para montar os namespaces antes de fazer o lowering.
    pub(super) fn declared_functions(&mut self) -> Vec<crate::lower::NamespaceFunction> {
        let _ = self.collect_signatures();
        let mut functions: Vec<_> = self
            .signatures
            .iter()
            .filter(|(name, _)| name.as_str() != "inicio")
            .map(|(name, signature)| crate::lower::NamespaceFunction {
                name: name.clone(),
                parameters: signature.parameters.iter().map(|p| p.ty).collect(),
                parameter_names: signature
                    .parameters
                    .iter()
                    .map(|parameter| parameter.name.clone())
                    .collect(),
                return_type: signature.return_type,
            })
            .collect();
        functions.sort_by(|a, b| a.name.cmp(&b.name));
        functions
    }

    /// Os tipos do arquivo, para o namespace da biblioteca: os registros e
    /// enums dele (nome sem o projeto), os importados de outras bibliotecas
    /// (nome qualificado) e os `Resultado`/`Opcao` usados.
    pub(super) fn declared_types(&self) -> Vec<hir::NamespaceType> {
        let mut types: Vec<hir::NamespaceType> = self
            .record_types
            .iter()
            .map(|definition| hir::NamespaceType {
                id: definition.id,
                name: definition.name.clone(),
                kind: hir::NamespaceTypeKind::Record(
                    definition
                        .fields
                        .iter()
                        .map(|field| (field.name.clone(), field.ty))
                        .collect(),
                ),
            })
            .collect();
        types.extend(self.enum_types.iter().map(|definition| {
            hir::NamespaceType {
                id: definition.id,
                name: definition.name.clone(),
                kind: match definition.builtin {
                    Some(builtin) => hir::NamespaceTypeKind::Builtin(builtin),
                    None => hir::NamespaceTypeKind::Enum(
                        definition
                            .variants
                            .iter()
                            .map(|variant| (variant.name.clone(), variant.payload_types.clone()))
                            .collect(),
                    ),
                },
            }
        }));
        types.sort_by_key(|ty| ty.id.0);
        types
    }

    pub(super) fn project_namespace(&self, name: &str) -> Option<&crate::lower::Namespace> {
        self.namespaces
            .iter()
            .find(|namespace| namespace.name == name)
    }

    /// Programa e os avisos encontrados ao lê-lo.
    pub(super) fn program_with_warnings(
        mut self,
    ) -> Result<(hir::Program, Vec<Diagnostic>), Vec<Diagnostic>> {
        let program = self.program_inner()?;
        Ok((program, std::mem::take(&mut self.warnings)))
    }

    fn program_inner(&mut self) -> Result<hir::Program, Vec<Diagnostic>> {
        let mut diagnostics = self.collect_signatures();
        let start = self.current().span.start;
        let mut bindings = None;
        let mut body = None;
        let mut functions = Vec::new();
        while !matches!(self.current().kind, Kind::Eof) {
            if let Some((_, end)) = self
                .invalid_items
                .iter()
                .find(|(item_start, _)| *item_start == self.cursor)
            {
                self.cursor = *end;
                continue;
            }
            let item_start = self.cursor;
            if self.eat_keyword("registro") {
                if let Err(errors) = self.skip_record_definition() {
                    append_unique(&mut diagnostics, errors);
                    self.synchronize_top_level(item_start);
                }
                continue;
            }
            if self.eat_keyword("enum") {
                if let Err(errors) = self.skip_enum_definition() {
                    append_unique(&mut diagnostics, errors);
                    self.synchronize_top_level(item_start);
                }
                continue;
            }
            if self.eat_keyword("contrato") {
                if let Err(errors) = self.skip_contract_definition() {
                    append_unique(&mut diagnostics, errors);
                    self.synchronize_top_level(item_start);
                }
                continue;
            }
            if self.eat_keyword("implemente") {
                match self.parse_implementation_body() {
                    Ok(implementation_functions) => functions.extend(implementation_functions),
                    Err(errors) => {
                        append_unique(&mut diagnostics, errors);
                        self.synchronize_top_level(item_start);
                    }
                }
                continue;
            }
            let (name, header_span, _) = match self.function_header() {
                Ok(header) => header,
                Err(errors) => {
                    append_unique(&mut diagnostics, errors);
                    self.synchronize_top_level(item_start);
                    continue;
                }
            };
            let Some(signature) = self.signatures.get(&name).cloned() else {
                append_unique(
                    &mut diagnostics,
                    vec![Diagnostic::error(
                        "ferro.invalid-function",
                        format!("A função `{name}` não pôde ser analisada"),
                        header_span,
                    )],
                );
                self.synchronize_top_level(item_start);
                continue;
            };
            if let Err(errors) = self.begin_function(&signature) {
                append_unique(&mut diagnostics, errors);
                self.reset_function_state();
                self.synchronize_top_level(item_start);
                continue;
            }
            self.current_generic_parameters = signature.generic_parameters.clone();
            let (function_body, tail_expression, body_span) = match self.block(true, true) {
                Ok(block) => block,
                Err(errors) => {
                    append_unique(&mut diagnostics, errors);
                    self.reset_function_state();
                    self.synchronize_top_level(item_start);
                    continue;
                }
            };
            if let Some(tail) = &tail_expression {
                if signature.return_type.is_none() {
                    append_unique(
                        &mut diagnostics,
                        vec![Diagnostic::error(
                            "ferro.implicit-return-without-type",
                            "Função sem tipo de retorno não pode terminar em expressão",
                            syntax_span(tail.span),
                        )],
                    );
                    self.reset_function_state();
                    continue;
                }
                if Some(tail.ty) != signature.return_type {
                    append_unique(
                        &mut diagnostics,
                        vec![Diagnostic::error(
                            "ferro.return-type-mismatch",
                            "A expressão final não corresponde ao tipo de retorno declarado",
                            syntax_span(tail.span),
                        )],
                    );
                    self.reset_function_state();
                    continue;
                }
            } else if !self.function_has_syntax_error
                && signature.return_type.is_some()
                && !guarantees_return(&function_body)
            {
                append_unique(
                    &mut diagnostics,
                    vec![Diagnostic::error(
                        "ferro.missing-return",
                        format!("A função `{name}` precisa retornar um valor em todos os caminhos"),
                        body_span,
                    )],
                );
                self.reset_function_state();
                continue;
            }
            let local_bindings = std::mem::take(&mut self.bindings);
            let function_span = header_span.join(body_span);
            if name == "inicio" {
                bindings = Some(local_bindings);
                body = Some(function_body);
            } else {
                functions.push(hir::Function {
                    id: signature.id.expect("função auxiliar tem ID"),
                    source_name: name,
                    parameters: (0..signature.parameters.len() as u32)
                        .map(hir::BindingId)
                        .collect(),
                    bindings: local_bindings,
                    return_type: signature.return_type,
                    generic_parameters: signature.generic_parameters.clone(),
                    body: function_body,
                    tail_expression,
                    span: to_hir_span(function_span),
                });
            }
            self.reset_function_state();
        }
        append_unique(&mut diagnostics, std::mem::take(&mut self.diagnostics));
        if !diagnostics.is_empty() {
            return Err(diagnostics);
        }
        let (bindings, body) = match (bindings, body) {
            (Some(bindings), Some(body)) => (bindings, body),
            _ if !self.require_entry => (Vec::new(), Vec::new()),
            _ => {
                return Err(vec![Diagnostic::error(
                    "ferro.entry-function",
                    "O programa precisa declarar uma única função inicio()",
                    self.current().span,
                )]);
            }
        };
        let end = self.previous_span().end;
        Ok(hir::Program {
            record_types: std::mem::take(&mut self.record_types),
            enum_types: std::mem::take(&mut self.enum_types),
            contracts: std::mem::take(&mut self.contracts),
            contract_implementations: std::mem::take(&mut self.contract_implementations),
            bindings,
            body,
            functions,
            span: hir::Span::in_source(self.source_id, start, end),
        })
    }

    fn lookup(&self, name: &str) -> Option<Symbol> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).copied())
    }
    fn is_keyword(&self, word: &str) -> bool {
        matches!(&self.current().kind, Kind::Ident(name) if name == word)
    }
    fn eat_keyword(&mut self, word: &str) -> bool {
        if self.is_keyword(word) {
            self.advance();
            true
        } else {
            false
        }
    }
    fn keyword(&mut self, word: &str) -> Result<(), Vec<Diagnostic>> {
        if self.eat_keyword(word) {
            Ok(())
        } else {
            self.fail(
                "ferro.expected-keyword",
                format!("Esperado `{word}`"),
                self.current().span,
            )
        }
    }
    fn identifier(&mut self) -> Result<(String, Span), Vec<Diagnostic>> {
        let token = self.advance();
        if let Kind::Ident(name) = token.kind {
            Ok((name, token.span))
        } else {
            self.fail("ferro.expected-identifier", "Esperado nome", token.span)
        }
    }
    fn expect(&mut self, expected: Kind, message: &str) -> Result<Token, Vec<Diagnostic>> {
        if std::mem::discriminant(&self.current().kind) == std::mem::discriminant(&expected) {
            Ok(self.advance())
        } else {
            self.fail("ferro.unexpected-token", message, self.current().span)
        }
    }
    fn eat(&mut self, expected: &Kind) -> bool {
        if std::mem::discriminant(&self.current().kind) == std::mem::discriminant(expected) {
            self.advance();
            true
        } else {
            false
        }
    }
    fn advance(&mut self) -> Token {
        let token = self.current().clone();
        if !matches!(token.kind, Kind::Eof) {
            self.cursor += 1;
        }
        token
    }
    fn current(&self) -> &Token {
        &self.tokens[self.cursor.min(self.tokens.len() - 1)]
    }
    fn previous_span(&self) -> Span {
        self.tokens[self.cursor.saturating_sub(1)].span
    }
    fn fail<T>(
        &self,
        code: &'static str,
        message: impl Into<String>,
        span: Span,
    ) -> Result<T, Vec<Diagnostic>> {
        Err(vec![Diagnostic::error(code, message, span)])
    }
}

/// Analisa uma expressão de breakpoint em um escopo composto pelos bindings
/// fornecidos. A ordem dos bindings define os `BindingId`s, permitindo que o
/// chamador alinhe a HIR aos slots locais do frame pausado.
pub(super) fn parse_debug_condition(
    source: &str,
    bindings: &[(String, hir::Type, bool)],
) -> Result<hir::Expr, Vec<Diagnostic>> {
    if source.len() > 256 {
        return Err(vec![Diagnostic::error(
            "ferro.debug-condition-too-long",
            "A condição do breakpoint excede 256 bytes",
            Span::new(0, source.len().min(u32::MAX as usize) as u32),
        )]);
    }
    let (tokens, mut diagnostics) = crate::lexer::lex(source);
    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }
    if tokens.len() > 256 {
        return Err(vec![Diagnostic::error(
            "ferro.debug-condition-too-many-tokens",
            "A condição do breakpoint excede 256 tokens",
            Span::new(0, source.len() as u32),
        )]);
    }
    let mut nesting = 0usize;
    for token in &tokens {
        match &token.kind {
            Kind::LParen => {
                nesting += 1;
                if nesting > 64 {
                    return Err(vec![Diagnostic::error(
                        "ferro.debug-condition-too-deep",
                        "A condição do breakpoint excede 64 níveis de aninhamento",
                        token.span,
                    )]);
                }
            }
            Kind::RParen => nesting = nesting.saturating_sub(1),
            _ => {}
        }
    }
    let mut parser = Parser::new(tokens, source.to_owned());
    parser.bindings = bindings
        .iter()
        .enumerate()
        .map(|(index, (name, ty, active))| hir::Binding {
            id: hir::BindingId(index as u32),
            source_name: if *active { name.clone() } else { String::new() },
            ty: *ty,
            mutability: hir::Mutability::Immutable,
            is_const: false,
            span: Span::default(),
        })
        .collect();
    parser.scopes = vec![
        bindings
            .iter()
            .enumerate()
            .filter(|(_, (_, _, active))| *active)
            .map(|(index, (name, ty, _))| {
                (
                    name.clone(),
                    Symbol {
                        id: hir::BindingId(index as u32),
                        ty: *ty,
                        mutability: hir::Mutability::Immutable,
                    },
                )
            })
            .collect(),
    ];
    let expression = parser.expression(0)?;
    if expression.ty != hir::Type::Boolean {
        return Err(vec![Diagnostic::error(
            "ferro.debug-condition-not-boolean",
            "A condição do breakpoint precisa resultar em logico",
            expression.span,
        )]);
    }
    if !matches!(parser.current().kind, Kind::Eof) {
        diagnostics.push(Diagnostic::error(
            "ferro.debug-condition-trailing-input",
            "Texto inesperado após a condição do breakpoint",
            parser.current().span,
        ));
        return Err(diagnostics);
    }
    Ok(expression)
}
