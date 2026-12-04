use crate::span::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// One error or warning, from any stage.
///
/// M0 carries only what the parser needs. Codes, secondary labels, notes and
/// fixes arrive with the diagnostics work in M1 (PLAN.md section 5.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub message: String,
    pub span: Span,
}

impl Diagnostic {
    pub fn error(message: impl Into<String>, span: Span) -> Self {
        Self {
            severity: Severity::Error,
            message: message.into(),
            span,
        }
    }

    /// A one-line rendering: `file:line:column: severity: message`.
    pub fn render_short(&self, file: &str, source: &str) -> String {
        let (line, column) = self.span.line_col(source);
        let severity = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        format!("{file}:{line}:{column}: {severity}: {}", self.message)
    }
}
