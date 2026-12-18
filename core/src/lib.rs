//! Everything after parsing: dialects, typechecking, the interpreter, the SMT
//! layer and the proof engines.
//!
//! This crate must compile to WebAssembly, so it does no I/O and starts no
//! processes. Solvers are reached through a trait that the host implements.

mod causality;
mod chc;
pub mod codes;
pub mod contract;
mod encode;
mod engines;
mod generated;
pub mod graph;
mod include;
mod interp;
mod intervals;
mod invgen;
pub mod kind2;
pub mod machine;
pub mod prove;
mod refine;
#[cfg(feature = "report")]
pub mod report;
pub mod smt;
pub mod text;
pub mod trace;
mod typecheck;
mod types;
mod unguarded;
mod value;

use std::fmt;

pub use include::{Included, Includes, NoIncludes};
pub use interp::{SimError, Simulator, Step};
pub use typecheck::{Signature, Symbols};
pub use types::{Range, Size, Type};
pub use value::Value;

pub use lustre_parser::{
    Code, Diagnostic, Dialect, Edit, Explanation, Label, Location, Severity, SourceFile, Sources,
    Span, Style, Suggestion, ast,
};

/// How to read a program: the dialect it is written in, together with the
/// settings of that dialect's feature flags.
///
/// Feature flags belong to a dialect. Each dialect defines its own set, and a
/// flag of one dialect means nothing in another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Options {
    Kind2(kind2::Features),
}

impl Default for Options {
    fn default() -> Self {
        Self::for_dialect(Dialect::default())
    }
}

impl Options {
    /// Whether `feature` of the `kind2` dialect is on.
    pub fn kind2(&self, feature: kind2::Feature) -> bool {
        match self {
            Options::Kind2(features) => features.is_enabled(feature),
        }
    }

    /// The dialect with its default feature settings.
    pub fn for_dialect(dialect: Dialect) -> Self {
        match dialect {
            Dialect::Kind2 => Options::Kind2(kind2::Features::default()),
        }
    }

    pub fn dialect(&self) -> Dialect {
        match self {
            Options::Kind2(_) => Dialect::Kind2,
        }
    }

    /// The feature flags that `dialect` defines, with their descriptions and
    /// default settings.
    pub fn features_of(dialect: Dialect) -> Vec<FeatureInfo> {
        match dialect {
            Dialect::Kind2 => {
                let defaults = kind2::Features::default();
                kind2::Feature::ALL
                    .iter()
                    .map(|feature| FeatureInfo {
                        name: feature.name(),
                        description: feature.description(),
                        default: defaults.is_enabled(*feature),
                    })
                    .collect()
            }
        }
    }

    /// The names of the feature flags that `dialect` defines.
    pub fn feature_names(dialect: Dialect) -> Vec<&'static str> {
        match dialect {
            Dialect::Kind2 => kind2::Feature::ALL.iter().map(|f| f.name()).collect(),
        }
    }

    /// Switches a feature of this dialect, by name.
    pub fn set_feature(&mut self, name: &str, enabled: bool) -> Result<(), UnknownFeature> {
        match self {
            Options::Kind2(features) => match kind2::Feature::from_name(name) {
                Some(feature) => {
                    features.set(feature, enabled);
                    Ok(())
                }
                None => Err(UnknownFeature {
                    name: name.to_owned(),
                    dialect: Dialect::Kind2,
                }),
            },
        }
    }
}

/// A feature flag of a dialect, for people choosing settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeatureInfo {
    pub name: &'static str,
    pub description: &'static str,
    /// Whether it is on unless switched.
    pub default: bool,
}

/// A feature name that the dialect does not define.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownFeature {
    pub name: String,
    pub dialect: Dialect,
}

impl fmt::Display for UnknownFeature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "dialect `{}` has no feature `{}`; its features are: {}",
            self.dialect.name(),
            self.name,
            Options::feature_names(self.dialect).join(", ")
        )
    }
}

impl std::error::Error for UnknownFeature {}

/// A program after all checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Analysis {
    /// The program's files: the one given and those it includes. Every span
    /// indexes their joined text.
    pub sources: Sources,
    pub program: ast::Program,
    /// The dialect and its feature flags that the program was read with.
    pub options: Options,
    /// Every contract, as a node without a body (see [`contract`]).
    pub contracts: contract::Contracts,
    /// The resolved names. Complete only if there are no errors.
    pub symbols: Symbols,
    /// Every problem found, in source order.
    pub diagnostics: Vec<Diagnostic>,
}

impl Analysis {
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity == Severity::Error)
    }
}

/// Parses and checks `source`, a program of one file that includes no other:
/// syntax, the dialect's feature flags, names, types, and causality.
/// Whether `node` is one the analysis generated for `any`, `choose` or a
/// type ascription, which nobody wrote and nobody runs on its own.
pub fn is_generated(node: &str) -> bool {
    generated::written(node).is_some()
}

pub fn analyze(source: &str, options: &Options) -> Analysis {
    analyze_files(Sources::new("input.lus", source), &NoIncludes, options)
}

/// Parses and checks the program whose first file is the one in `sources`,
/// with the files it includes, read by `includes`.
pub fn analyze_files(mut sources: Sources, includes: &dyn Includes, options: &Options) -> Analysis {
    let mut diagnostics = Vec::new();
    let mut program =
        include::read_program(&mut sources, includes, options.dialect(), &mut diagnostics);
    generated::generate(&mut program, &mut diagnostics);
    refine::generate(&mut program, &mut sources, &mut diagnostics);

    // After a syntax error, or without an included file, parts of the program
    // are missing. Checking the rest would report the gaps as unknown names
    // and missing equations.
    let complete = !diagnostics.iter().any(|diagnostic| {
        [
            lustre_parser::codes::UNKNOWN_CHARACTER,
            lustre_parser::codes::SYNTAX_ERROR,
            codes::INCLUDE_NOT_FOUND,
        ]
        .contains(&diagnostic.code)
    });

    match options {
        Options::Kind2(features) => kind2::check(&program, features, &mut diagnostics),
    }
    let contracts = contract::Contracts::of(&program);
    let mut symbols = Symbols::default();
    if complete {
        symbols = typecheck::check(
            &program,
            &contracts,
            options,
            sources.text(),
            &mut diagnostics,
        );
        typecheck::resolve_fields(&mut program, &symbols.fields);
        causality::check(&program, &contracts, &symbols, &mut diagnostics);
        unguarded::check(&program, &mut diagnostics);
    }

    diagnostics.sort_by_key(|diagnostic| diagnostic.primary.span.start);
    // A type that is written once can be resolved in several passes.
    diagnostics.dedup();
    Analysis {
        sources,
        program,
        options: options.clone(),
        contracts,
        symbols,
        diagnostics,
    }
}

/// Reports every problem found in `source`, in source order.
pub fn check(source: &str, options: &Options) -> Vec<Diagnostic> {
    analyze(source, options).diagnostics
}

/// The long-form explanation of every diagnostic code, ordered by code.
pub fn explanations() -> Vec<&'static Explanation> {
    let mut all: Vec<&Explanation> = lustre_parser::codes::EXPLANATIONS
        .iter()
        .chain(codes::EXPLANATIONS)
        .collect();
    all.sort_by_key(|explanation| explanation.code.0);
    all
}

/// The explanation of one code. The lookup ignores case.
pub fn explain(code: &str) -> Option<&'static Explanation> {
    explanations()
        .into_iter()
        .find(|explanation| explanation.code.0.eq_ignore_ascii_case(code))
}
