//! The diagnostic codes that this crate reports. The parser's own codes are in
//! `lustre_parser::codes`.

use crate::{Code, Explanation};

pub const FBY: Code = Code("E0102");
pub const ENUM_ALIAS: Code = Code("E0103");

pub const MISMATCHED_TYPES: Code = Code("E0201");
pub const UNKNOWN_NAME: Code = Code("E0202");
pub const ALREADY_DECLARED: Code = Code("E0203");
pub const WRONG_ARGUMENT_COUNT: Code = Code("E0204");
pub const CANNOT_DEFINE: Code = Code("E0205");
pub const NOT_DEFINED: Code = Code("E0206");
pub const DEFINED_TWICE: Code = Code("E0207");
pub const CAUSALITY_CYCLE: Code = Code("E0208");
pub const RECURSION: Code = Code("E0209");
pub const STATE_IN_FUNCTION: Code = Code("E0210");
pub const NOT_CONSTANT: Code = Code("E0211");
pub const INCLUDE_NOT_FOUND: Code = Code("E0212");
pub const EMPTY_RANGE: Code = Code("E0213");
pub const READS_OUTPUT: Code = Code("E0214");
pub const CLOCK_MISMATCH: Code = Code("E0215");
pub const MISPLACED_ASSUMPTION_VARS: Code = Code("E0216");
pub const UNUSED_VARIABLE: Code = Code("W0201");
pub const OUT_OF_BOUNDS: Code = Code("W0202");
pub const HIDDEN_GHOST: Code = Code("W0203");
pub const DUPLICATE_FIELD: Code = Code("W0204");
pub const UNGUARDED_PRE: Code = Code("W0205");

macro_rules! explanations {
    ($($code:ident: $summary:literal,)*) => {
        pub const EXPLANATIONS: &[Explanation] = &[$(
            Explanation {
                code: $code,
                summary: $summary,
                text: include_str!(concat!("explanations/", stringify!($code), ".md")),
            },
        )*];
    };
}

explanations! {
    FBY: "the `fby` operator, while the feature is off",
    ENUM_ALIAS: "a second name for an enumeration type",
    MISMATCHED_TYPES: "a value of one type where another type is required",
    UNKNOWN_NAME: "a name that is not declared",
    ALREADY_DECLARED: "a name that is declared twice",
    WRONG_ARGUMENT_COUNT: "a call with too few or too many arguments",
    CANNOT_DEFINE: "an equation for an input or a constant",
    NOT_DEFINED: "an output or local variable without an equation",
    DEFINED_TWICE: "two equations for one variable",
    CAUSALITY_CYCLE: "a variable that depends on itself within one step",
    RECURSION: "a node that calls itself",
    STATE_IN_FUNCTION: "a function that keeps state",
    NOT_CONSTANT: "a constant whose value depends on a variable",
    INCLUDE_NOT_FOUND: "an `include` of a file that cannot be read",
    EMPTY_RANGE: "a subrange whose lower bound is greater than its upper bound",
    READS_OUTPUT: "an assumption that reads an output of the same step",
    CLOCK_MISMATCH: "a value on a clock where it does not belong",
    MISPLACED_ASSUMPTION_VARS: "`assumption_vars` in a contract declaration",
    UNUSED_VARIABLE: "a local variable that nothing reads",
    OUT_OF_BOUNDS: "a constant index outside an array",
    HIDDEN_GHOST: "a ghost variable that an input or output of the same name hides",
    DUPLICATE_FIELD: "a record type that declares a field twice",
    UNGUARDED_PRE: "a `pre` that may be read in the first step",
}
