use ferro_hir::{Diagnostic, Program, SourceId};

use crate::{lexer, parser::Parser};

/// Analisa sintaxe e regras iniciais de Ferro e produz HIR tipada.
pub fn lower(source: &str) -> Result<Program, Vec<Diagnostic>> {
    lower_with(source, &LowerOptions::default())
}

/// Tipo de um campo de registro sintetizado fora do código-fonte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExternalType {
    Integer,
    Boolean,
    String,
    VectorString,
    /// Registro ou enum pelo nome: outro registro externo ou um tipo
    /// declarado no próprio arquivo (resolvido depois de lê-lo).
    Named(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalField {
    pub name: String,
    pub ty: ExternalType,
}

/// Registro que existe para o programa sem estar no código-fonte, como a
/// janela de uma tela `.design` vista pelo code-behind (ADR 0018).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalRecord {
    pub name: String,
    pub fields: Vec<ExternalField>,
}

pub use ferro_hir::{
    Namespace, NamespaceConstant, NamespaceFunction, NamespaceType, NamespaceTypeKind,
    NamespaceValue,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LowerOptions {
    /// Registros registrados antes do código, na ordem dada; um registro só
    /// pode citar pelo nome os externos que vêm antes dele.
    pub records: Vec<ExternalRecord>,
    /// Exige `funcao inicio()`. O code-behind de uma tela não tem `inicio`:
    /// quem chama os handlers é a janela.
    pub require_entry: bool,
    /// Arquivo de origem associado aos spans produzidos pelo lowering.
    pub source_id: SourceId,
    /// Namespaces de bibliotecas do programa (`Regras.calcular`, ...).
    /// Namespaces embutidos (`Texto`, `Graficos`, ...) sempre vêm primeiro.
    pub namespaces: Vec<Namespace>,
}

impl Default for LowerOptions {
    fn default() -> Self {
        Self {
            records: Vec::new(),
            require_entry: true,
            source_id: SourceId::DEFAULT,
            namespaces: Vec::new(),
        }
    }
}

/// [`lower`] com registros externos e a exigência de `inicio` configurável.
pub fn lower_with(source: &str, options: &LowerOptions) -> Result<Program, Vec<Diagnostic>> {
    lower_with_warnings(source, options).map(|(program, _)| program)
}

/// Verdadeiro quando a fonte declara `funcao inicio()`, mesmo com corpo vazio.
pub fn has_entry(source: &str) -> bool {
    let (tokens, _) = lexer::lex_in(source, SourceId::DEFAULT);
    tokens.windows(2).any(|window| {
        matches!(
            (&window[0].kind, &window[1].kind),
            (lexer::Kind::Ident(a), lexer::Kind::Ident(b))
                if a == "funcao" && b == "inicio"
        )
    })
}

/// Assinaturas das funções declaradas em uma fonte, para construir os
/// namespaces antes de analisar as chamadas qualificadas. Erros de sintaxe
/// são tratados pelo `lower_with` de cada fonte.
/// Assinaturas e tipos (`registro`, `enum`) de uma biblioteca, lida com os
/// namespaces das bibliotecas que ela referencia: o que vai no namespace dela.
/// Os registros e enums do próprio arquivo vêm com o nome sem o projeto.
pub fn declared_namespace(
    source: &str,
    options: &LowerOptions,
) -> (Vec<NamespaceFunction>, Vec<NamespaceType>) {
    let (tokens, _) = lexer::lex_in(source, options.source_id);
    let mut parser =
        Parser::new_in(tokens, source.to_owned(), options.source_id).with_options(&LowerOptions {
            require_entry: false,
            ..options.clone()
        });
    let functions = parser.declared_functions();
    let types = parser.declared_types();
    (functions, types)
}

pub fn declared_functions(source: &str) -> Vec<NamespaceFunction> {
    let (tokens, _) = lexer::lex_in(source, SourceId::DEFAULT);
    Parser::new_in(tokens, source.to_owned(), SourceId::DEFAULT)
        .with_options(&LowerOptions {
            require_entry: false,
            ..LowerOptions::default()
        })
        .declared_functions()
}

/// [`lower_with`] que também devolve os avisos: o programa roda, mas algo
/// merece atenção.
pub fn lower_with_warnings(
    source: &str,
    options: &LowerOptions,
) -> Result<(Program, Vec<Diagnostic>), Vec<Diagnostic>> {
    let (tokens, diagnostics) = lexer::lex_in(source, options.source_id);
    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }
    Parser::new_in(tokens, source.to_owned(), options.source_id)
        .with_options(options)
        .program_with_warnings()
}
