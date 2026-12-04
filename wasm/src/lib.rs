//! The JavaScript-facing API of the toolchain.
//!
//! M0 exposes one function to prove the crate boundary. The real API (`check`,
//! `sim`, `prove` with a host-supplied solver session) and the TypeScript
//! wrapper arrive in M4.

use lustre_core::Dialect;
use wasm_bindgen::prelude::wasm_bindgen;

/// Checks a program and returns one line per problem, in source order.
#[wasm_bindgen]
pub fn check(source: &str) -> Vec<String> {
    lustre_core::check(source, Dialect::default())
        .iter()
        .map(|diagnostic| diagnostic.render_short("input", source))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::check;

    #[test]
    fn check_returns_one_line_per_problem() {
        assert_eq!(
            check("node n(x: int) returns (y: int); let y = x; tel"),
            [""; 0]
        );
        assert_eq!(
            check("node n(x: int) returns (y: int); let y = x tel"),
            ["input:1:44: error: missing ';' at 'tel'"]
        );
    }
}
