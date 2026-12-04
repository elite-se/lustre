//! The one diagnostic type that every stage of the toolchain reports with, and
//! its text renderer.
//!
//! Diagnostics are data: no stage prints. The CLI renders them as text, and
//! the web app reads the same fields to draw underlines and offer fixes.

use annotate_snippets::{Annotation, AnnotationKind, Group, Level, Patch, Renderer, Snippet};

use crate::span::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// A stable identifier such as `E0002`. Each code has a long-form explanation;
/// see [`Explanation`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Code(pub &'static str);

impl std::fmt::Display for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

/// The long-form text behind a [`Code`], as shown by `lustre explain`.
#[derive(Clone, Copy, Debug)]
pub struct Explanation {
    pub code: Code,
    /// One line that says what the code is about.
    pub summary: &'static str,
    pub text: &'static str,
}

/// A piece of source with a remark attached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    pub span: Span,
    /// May be empty: the span is then underlined without text.
    pub message: String,
}

/// A concrete change to the source that would fix the problem.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub message: String,
    pub edits: Vec<Edit>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    /// The text to replace. An empty span inserts.
    pub span: Span,
    pub replacement: String,
}

/// One error or warning, from any stage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: Code,
    pub message: String,
    /// Where the problem is.
    pub primary: Label,
    /// Other places that help to understand it.
    pub secondary: Vec<Label>,
    /// Why this is a problem.
    pub notes: Vec<String>,
    /// What to do about it, in words.
    pub help: Vec<String>,
    /// What to do about it, as edits.
    pub suggestions: Vec<Suggestion>,
}

impl Diagnostic {
    pub fn error(code: Code, message: impl Into<String>, span: Span) -> Self {
        Self::new(Severity::Error, code, message, span)
    }

    pub fn warning(code: Code, message: impl Into<String>, span: Span) -> Self {
        Self::new(Severity::Warning, code, message, span)
    }

    fn new(severity: Severity, code: Code, message: impl Into<String>, span: Span) -> Self {
        Self {
            severity,
            code,
            message: message.into(),
            primary: Label {
                span,
                message: String::new(),
            },
            secondary: Vec::new(),
            notes: Vec::new(),
            help: Vec::new(),
            suggestions: Vec::new(),
        }
    }

    /// Sets the text shown at the primary span.
    pub fn label(mut self, message: impl Into<String>) -> Self {
        self.primary.message = message.into();
        self
    }

    pub fn secondary(mut self, span: Span, message: impl Into<String>) -> Self {
        self.secondary.push(Label {
            span,
            message: message.into(),
        });
        self
    }

    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }

    pub fn help(mut self, help: impl Into<String>) -> Self {
        self.help.push(help.into());
        self
    }

    /// Suggests replacing `span` with `replacement`.
    pub fn suggest(
        mut self,
        message: impl Into<String>,
        span: Span,
        replacement: impl Into<String>,
    ) -> Self {
        self.suggestions.push(Suggestion {
            message: message.into(),
            edits: vec![Edit {
                span,
                replacement: replacement.into(),
            }],
        });
        self
    }

    /// Renders the diagnostic the way the Rust compiler would: a headline, the
    /// source lines with the spans underlined, then notes, help and fixes.
    pub fn render(&self, file: &str, source: &str, style: Style) -> String {
        let level = match self.severity {
            Severity::Error => Level::ERROR,
            Severity::Warning => Level::WARNING,
        };

        fn annotate(kind: AnnotationKind, label: &Label) -> Annotation<'_> {
            let annotation = kind.span(label.span.start..label.span.end);
            if label.message.is_empty() {
                annotation
            } else {
                annotation.label(label.message.as_str())
            }
        }
        let mut snippet = Snippet::source(source)
            .path(file)
            .annotation(annotate(AnnotationKind::Primary, &self.primary));
        for label in &self.secondary {
            snippet = snippet.annotation(annotate(AnnotationKind::Context, label));
        }

        let mut main = level
            .primary_title(self.message.as_str())
            .id(self.code.0)
            .element(snippet);
        for note in &self.notes {
            main = main.element(Level::NOTE.message(note.as_str()));
        }
        for help in &self.help {
            main = main.element(Level::HELP.message(help.as_str()));
        }

        let mut report: Vec<Group<'_>> = vec![main];
        for suggestion in &self.suggestions {
            let mut patched = Snippet::source(source).path(file);
            for edit in &suggestion.edits {
                patched = patched.patch(Patch::new(
                    edit.span.start..edit.span.end,
                    edit.replacement.as_str(),
                ));
            }
            report.push(
                Level::HELP
                    .secondary_title(suggestion.message.as_str())
                    .element(patched),
            );
        }

        let renderer = match style {
            Style::Plain => Renderer::plain(),
            Style::Colored => Renderer::styled(),
        };
        renderer.render(&report)
    }
}

/// How [`Diagnostic::render`] decorates its output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Text only. Stable, so tests compare against it.
    Plain,
    /// With ANSI colour codes, for a terminal.
    Colored,
}
