//! The diagnostic codes that this crate reports. The parser's own codes are in
//! `lustre_parser::codes`.

use crate::{Code, Explanation};

pub const FBY: Code = Code("E0102");

pub const EXPLANATIONS: &[Explanation] = &[Explanation {
    code: FBY,
    summary: "the `fby` operator, while the feature is off",
    text: include_str!("explanations/E0102.md"),
}];
