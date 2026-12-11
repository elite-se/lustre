//! Lustre parser.
//!
//! The public API is [`parse`]: source text and a dialect in, our own AST and
//! syntax diagnostics out. No ANTLR type appears in it, so the parser
//! technology can be replaced without touching any other package.

pub mod ast;
pub mod codes;
mod diagnostic;
mod kind2;
mod shift;
mod sources;
mod span;

/// Output of the ANTLR tool; see `scripts/generate.sh`. Never edit by hand.
#[allow(clippy::all, clippy::pedantic, unsafe_code, unused, nonstandard_style)]
mod generated {
    #[rustfmt::skip]
    pub mod kind2baselistener;
    #[rustfmt::skip]
    pub mod kind2lexer;
    #[rustfmt::skip]
    pub mod kind2listener;
    #[rustfmt::skip]
    pub mod kind2parser;
}

pub use diagnostic::{Code, Diagnostic, Edit, Explanation, Label, Severity, Style, Suggestion};
pub use sources::{Location, SourceFile, Sources};
pub use span::Span;

/// A named variant of the Lustre language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dialect {
    /// A subset of the language accepted by the Kind 2 model checker.
    #[default]
    Kind2,
}

/// The result of parsing one source file.
///
/// A program is always returned. After syntax errors it holds whatever could
/// be recovered, and `diagnostics` says what went wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parsed {
    pub program: ast::Program,
    pub diagnostics: Vec<Diagnostic>,
}

impl Parsed {
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
    }
}

impl Dialect {
    pub const ALL: &[Dialect] = &[Dialect::Kind2];

    /// The name used on the command line and in messages.
    pub fn name(self) -> &'static str {
        match self {
            Dialect::Kind2 => "kind2",
        }
    }

    /// One sentence for people choosing a dialect.
    pub fn description(self) -> &'static str {
        match self {
            Dialect::Kind2 => {
                "The Lustre of the Kind 2 model checker, version 3.0.0, and the subset of it that this toolchain supports."
            }
        }
    }

    pub fn from_name(name: &str) -> Option<Dialect> {
        Self::ALL.iter().copied().find(|d| d.name() == name)
    }
}

pub fn parse(source: &str, dialect: Dialect) -> Parsed {
    match dialect {
        Dialect::Kind2 => kind2::parse(source),
    }
}

/// Parses file `file` of `sources`. Its spans index the text of all files.
pub fn parse_file(sources: &Sources, file: usize, dialect: Dialect) -> Parsed {
    use shift::Shift as _;

    let file = &sources.files()[file];
    let mut parsed = parse(sources.file_text(file), dialect);
    if file.start > 0 {
        parsed.program.shift(file.start);
        parsed.diagnostics.shift(file.start);
    }
    parsed
}
