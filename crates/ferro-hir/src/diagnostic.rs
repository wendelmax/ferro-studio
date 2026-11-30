//! Diagnósticos produzidos pelo frontend, compilador e geradores.

use std::fmt;

use crate::{Span, line_col};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Severity::Error => f.write_str("erro"),
            Severity::Warning => f.write_str("aviso"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    /// Código estável, útil para testes e para a UI (ex.: `ferro.expected-token`).
    pub code: &'static str,
    pub message: String,
    pub span: Span,
    /// Dica opcional exibida abaixo da mensagem.
    pub help: Option<String>,
}

impl Diagnostic {
    pub fn error(code: &'static str, message: impl Into<String>, span: Span) -> Self {
        Self {
            severity: Severity::Error,
            code,
            message: message.into(),
            span,
            help: None,
        }
    }

    pub fn warning(code: &'static str, message: impl Into<String>, span: Span) -> Self {
        Self {
            severity: Severity::Warning,
            code,
            message: message.into(),
            span,
            help: None,
        }
    }

    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Renderiza no formato `arquivo:linha:coluna: erro[código]: mensagem`.
    pub fn render(&self, source: &str, file: &str) -> String {
        let (line, column) = line_col(source, self.span.start);
        let mut out = format!(
            "{}:{}:{}: {}[{}]: {}",
            file, line, column, self.severity, self.code, self.message
        );

        if let Some(help) = &self.help {
            out.push_str("\n  ajuda: ");
            out.push_str(help);
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::Diagnostic;
    use crate::{SourceId, Span};

    #[test]
    fn render_usa_o_texto_e_o_arquivo_recebidos_mesmo_com_outra_fonte_no_span() {
        let diagnostic = Diagnostic::error(
            "ferro.test",
            "falhou",
            Span::in_source(SourceId(7), 2, 3),
        );
        assert_eq!(
            diagnostic.render("a\nbc", "outro.fer"),
            "outro.fer:2:1: erro[ferro.test]: falhou"
        );
    }
}
