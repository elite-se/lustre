//! The JavaScript-facing API of the toolchain.
//!
//! For now it exposes one function to prove the crate boundary. The real API
//! (`check`, `sim`, `prove` with a host-supplied solver session) and the
//! TypeScript wrapper arrive in M4.

use lustre_core::{Options, Style};
use wasm_bindgen::prelude::wasm_bindgen;

/// Checks a program and returns one rendered diagnostic per problem, in
/// source order.
#[wasm_bindgen]
pub fn check(source: &str) -> Vec<String> {
    lustre_core::check(source, &Options::default())
        .iter()
        .map(|diagnostic| diagnostic.render("input", source, Style::Plain))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::check;

    #[test]
    fn check_returns_one_entry_per_problem() {
        assert_eq!(
            check("node n(x: int) returns (y: int); let y = x; tel"),
            [""; 0]
        );

        let problems = check("node n(x: int) returns (y: int); let y = x tel");
        assert_eq!(problems.len(), 1);
        assert!(problems[0].starts_with("error[E0002]: expected `;`, found `tel`"));
    }
}
