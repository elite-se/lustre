//! The diagnostic codes that the parser reports.

use crate::diagnostic::{Code, Explanation};

pub const UNKNOWN_CHARACTER: Code = Code("E0001");
pub const SYNTAX_ERROR: Code = Code("E0002");
pub const FOREIGN_OPERATOR: Code = Code("E0003");
pub const KEYWORD_PER_TYPE: Code = Code("E0004");
pub const UNTYPED_CONSTANT: Code = Code("E0005");
pub const IGNORED_CONTRACT: Code = Code("W0006");
pub const UNSUPPORTED: Code = Code("E0007");
pub const BLOCK: Code = Code("E0008");
pub const UNINITIALIZED_FRAME_VARIABLE: Code = Code("W0009");

pub const EXPLANATIONS: &[Explanation] = &[
    Explanation {
        code: UNKNOWN_CHARACTER,
        summary: "a character that cannot start any token",
        text: include_str!("explanations/E0001.md"),
    },
    Explanation {
        code: SYNTAX_ERROR,
        summary: "a token that the grammar does not allow at this place",
        text: include_str!("explanations/E0002.md"),
    },
    Explanation {
        code: FOREIGN_OPERATOR,
        summary: "an operator from another language",
        text: include_str!("explanations/E0003.md"),
    },
    Explanation {
        code: KEYWORD_PER_TYPE,
        summary: "several type declarations after one `type` keyword",
        text: include_str!("explanations/E0004.md"),
    },
    Explanation {
        code: UNTYPED_CONSTANT,
        summary: "a constant with a value and no type",
        text: include_str!("explanations/E0005.md"),
    },
    Explanation {
        code: IGNORED_CONTRACT,
        summary: "a contract in a line comment, which is not read",
        text: include_str!("explanations/W0006.md"),
    },
    Explanation {
        code: UNSUPPORTED,
        summary: "a construct that Kind 2 parses but does not support",
        text: include_str!("explanations/E0007.md"),
    },
    Explanation {
        code: BLOCK,
        summary: "a block of equations that breaks Kind 2's rules for blocks",
        text: include_str!("explanations/E0008.md"),
    },
    Explanation {
        code: UNINITIALIZED_FRAME_VARIABLE,
        summary: "a frame variable that may have no value in the first step",
        text: include_str!("explanations/W0009.md"),
    },
];
