//! Everything after parsing: dialects, typechecking, the interpreter, the SMT
//! layer and the proof engines.
//!
//! This crate must compile to WebAssembly, so it does no I/O and starts no
//! processes. Solvers are reached through a trait that the host implements.

pub use lustre_parser::{Diagnostic, Dialect, Severity, Span, ast};

/// Reports every problem found in `source`.
///
/// M0 runs the parser only. The feature gate joins in M1 and the typechecker
/// in M2.
pub fn check(source: &str, dialect: Dialect) -> Vec<Diagnostic> {
    lustre_parser::parse(source, dialect).diagnostics
}
