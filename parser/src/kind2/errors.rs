//! Turns the syntax errors that the lexer and the parser find into diagnostics.
//!
//! The lexer listener and the error strategy (`strategy.rs`) record facts: the
//! kind of error, the token found, the tokens expected.
//! [`Collector::into_diagnostics`] words them for a reader.

use std::cell::RefCell;
use std::rc::Rc;

use antlr4rust::error_listener::ErrorListener;
use antlr4rust::errors::ANTLRError;
use antlr4rust::int_stream::EOF;
use antlr4rust::recognizer::Recognizer;
use antlr4rust::token::{TOKEN_DEFAULT_CHANNEL, Token};
use antlr4rust::token_factory::TokenFactory;
use antlr4rust::{InputStream, TokenSource};

use super::span_from;
use crate::generated::kind2lexer::Kind2Lexer;
use crate::{Diagnostic, Span, codes};

/// How the input failed to fit the grammar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// One token is absent; the parser pretends it was there.
    Missing,
    /// One token is too many; the parser skips it.
    Extraneous,
    /// The token is not one of those that may follow.
    Mismatched,
    /// No alternative of the current rule fits the input, and the parser
    /// cannot say which tokens would have.
    NoAlternative,
}

enum Raw {
    /// The lexer could not start a token here. One-based line, zero-based
    /// column in characters.
    Lexer { line: isize, column: isize },
    Parser {
        kind: Kind,
        /// Inclusive byte range of the token that was found.
        found: (isize, isize),
        /// ANTLR's display names of the tokens that could have come instead.
        expected: Vec<String>,
    },
}

/// Collects syntax errors from the lexer and the parser.
#[derive(Clone, Default)]
pub(super) struct Collector(Rc<RefCell<Vec<Raw>>>);

pub(super) struct LexerErrors(Collector);

impl Collector {
    pub(super) fn for_lexer(&self) -> LexerErrors {
        LexerErrors(self.clone())
    }

    /// Called by the error strategy.
    pub(super) fn parser_error(&self, kind: Kind, found: (isize, isize), expected: Vec<String>) {
        self.0.borrow_mut().push(Raw::Parser {
            kind,
            found,
            expected,
        });
    }

    /// Words the collected errors, in the order they were found.
    pub(super) fn into_diagnostics(self, source: &str) -> Vec<Diagnostic> {
        let tokens = TokenEnds::lex(source);
        let raws = self.0.borrow();

        let unknown_at: Vec<usize> = raws
            .iter()
            .filter_map(|raw| match raw {
                Raw::Lexer { line, column } => Some(offset_of(source, *line, *column)),
                Raw::Parser { .. } => None,
            })
            .collect();

        let mut diagnostics = Vec::new();
        let mut last_unknown = None;
        for raw in raws.iter() {
            match raw {
                Raw::Lexer { line, column } => {
                    let start = offset_of(source, *line, *column);
                    // A run of unknown characters is one mistake.
                    if last_unknown != Some(start) {
                        diagnostics.push(unknown_character(source, start));
                    }
                    let width = source[start..].chars().next().map_or(0, char::len_utf8);
                    last_unknown = Some(start + width);
                }
                Raw::Parser {
                    kind,
                    found,
                    expected,
                } => {
                    // The parser never saw the unknown characters. If they
                    // stand right before the token it complains about, they
                    // are the cause, and they are reported already.
                    let found_start = usize::try_from(found.0).unwrap_or(0);
                    let previous_end = tokens.last_before(found_start).unwrap_or(0);
                    if unknown_at
                        .iter()
                        .any(|offset| (previous_end..found_start).contains(offset))
                    {
                        continue;
                    }
                    diagnostics.push(syntax_error(source, &tokens, *kind, *found, expected));
                }
            }
        }
        diagnostics
    }
}

impl<'a, T: Recognizer<'a>> ErrorListener<'a, T> for LexerErrors {
    fn syntax_error(
        &self,
        _recognizer: &T,
        _offending_symbol: Option<&<T::TF as TokenFactory<'a>>::Inner>,
        line: isize,
        column: isize,
        _msg: &str,
        _error: Option<&ANTLRError>,
    ) {
        self.0.0.borrow_mut().push(Raw::Lexer { line, column });
    }
}

/// Warns about every line comment that looks like a contract: Kind 2 reads
/// `(*@contract ... *)` as one, and `--@contract` as a comment, without a
/// word. The guarantees in it would silently go unchecked.
pub(super) fn ignored_contracts(source: &str) -> Vec<Diagnostic> {
    let mut lexer = Kind2Lexer::new(InputStream::new(source));
    lexer.remove_error_listeners();
    let mut diagnostics = Vec::new();
    loop {
        let token = lexer.next_token();
        if token.get_token_type() == EOF {
            return diagnostics;
        }
        let text = token.get_text();
        if token.get_channel() != TOKEN_DEFAULT_CHANNEL && text.starts_with("--@contract") {
            let start = span_from(token.get_start(), token.get_stop()).start;
            let line = text.trim_end();
            let span = Span::new(start, start + line.len());
            let replacement = format!("(*@contract{} *)", &line["--@contract".len()..]);
            diagnostics.push(
                Diagnostic::warning(codes::IGNORED_CONTRACT, "this contract is ignored", span)
                    .label("a line comment, not a contract")
                    .note("Kind 2 reads `--@contract` as a comment too")
                    .suggest("write the contract in a block comment", span, replacement),
            );
        }
    }
}

/// End offsets of the tokens the parser sees, in source order.
///
/// A missing token is reported where the previous token ends, so that a
/// comment or a line break in between does not move the error.
struct TokenEnds(Vec<usize>);

impl TokenEnds {
    fn lex(source: &str) -> Self {
        let mut lexer = Kind2Lexer::new(InputStream::new(source));
        lexer.remove_error_listeners();
        let mut ends = Vec::new();
        loop {
            let token = lexer.next_token();
            if token.get_token_type() == EOF {
                break;
            }
            if token.get_channel() == TOKEN_DEFAULT_CHANNEL {
                ends.push(span_from(token.get_start(), token.get_stop()).end);
            }
        }
        Self(ends)
    }

    /// The end of the last token that ends at or before `offset`.
    fn last_before(&self, offset: usize) -> Option<usize> {
        let count = self.0.partition_point(|end| *end <= offset);
        count.checked_sub(1).map(|index| self.0[index])
    }
}

fn unknown_character(source: &str, start: usize) -> Diagnostic {
    let Some(character) = source[start..].chars().next() else {
        return Diagnostic::error(
            codes::UNKNOWN_CHARACTER,
            "unexpected end of file",
            Span::new(start, start),
        );
    };
    let span = Span::new(start, start + character.len_utf8());
    if character == '"' {
        return Diagnostic::error(codes::UNKNOWN_CHARACTER, "unterminated string", span)
            .label("this string is not closed on its line");
    }
    Diagnostic::error(
        codes::UNKNOWN_CHARACTER,
        format!("unknown character `{character}`"),
        span,
    )
    .label("not part of any Lustre token")
}

/// `0X1F`, `0x1.8P1` and `0x`: a hexadecimal number written as Kind 2 does not
/// read it. The lexer splits it into a number and a name, and the name is
/// what the parser finds.
fn hexadecimal_mistake(source: &str, found: Span) -> Option<Diagnostic> {
    // The letters, digits and points that touch the found token from before.
    let before = &source[..found.start];
    let number = &before[before
        .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '.'))
        .map_or(0, |at| at + 1)..];
    let found_text = found.text(source);
    let first = Span::new(found.start, found.start + 1);

    if number == "0" && found_text.starts_with('X') {
        return Some(
            Diagnostic::error(
                codes::SYNTAX_ERROR,
                "a hexadecimal number starts with a lowercase `0x`",
                first,
            )
            .label("uppercase")
            .suggest("write a lowercase `x`", first, "x"),
        );
    }
    if number.starts_with("0x") && found_text.starts_with('P') {
        return Some(
            Diagnostic::error(
                codes::SYNTAX_ERROR,
                "the exponent of a hexadecimal number is written with a lowercase `p`",
                first,
            )
            .label("uppercase")
            .suggest("write a lowercase `p`", first, "p"),
        );
    }
    let digitless = found_text == "x" || found_text.starts_with("xp") || found_text == "x.";
    if number == "0" && digitless {
        return Some(
            Diagnostic::error(
                codes::SYNTAX_ERROR,
                "a hexadecimal number needs a digit after `0x`",
                Span::new(found.start - 1, found.start + 1),
            )
            .label("no digit follows"),
        );
    }
    None
}

fn syntax_error(
    source: &str,
    tokens: &TokenEnds,
    kind: Kind,
    found: (isize, isize),
    expected_names: &[String],
) -> Diagnostic {
    let found_span = {
        let span = span_from(found.0, found.1);
        let end = span.end.min(source.len());
        Span::new(span.start.min(end), end)
    };
    let found_text = match found_span.text(source) {
        "" => "end of file".to_owned(),
        text => format!("`{text}`"),
    };
    let expected = describe_expected(expected_names);
    // At the end of a property, the parser wants `;` or an ending that is
    // left unsaid: a missing `;`, as where `;` is all it wants.
    let ending = expected_names
        .iter()
        .any(|name| ENDINGS.contains(&name.as_str()));
    let kind = match kind {
        Kind::Mismatched if ending && expected == "`;`" => Kind::Missing,
        kind => kind,
    };

    // `1.`: Kind 2 wants a digit after the point. The lexer reads a number
    // and a `.` that starts a field.
    let before = source[..found_span.start].trim_end();
    if let Some(number) = before.strip_suffix('.')
        && number.ends_with(|c: char| c.is_ascii_digit())
        && expected == "an identifier"
    {
        let point = Span::new(before.len() - 1, before.len());
        let after_point = Span::new(before.len(), before.len());
        return Diagnostic::error(
            codes::SYNTAX_ERROR,
            "a real number needs a digit after the point",
            point,
        )
        .label("nothing follows the point")
        .suggest("add a zero", after_point, "0");
    }

    if let Some(diagnostic) = hexadecimal_mistake(source, found_span) {
        return diagnostic;
    }
    // `e when false(c)`: after `when` comes a clock.
    let before_found = source[..found_span.start].trim_end();
    let after_when = before_found.ends_with("when")
        && !before_found[..before_found.len() - 4]
            .ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
    if after_when && !matches!(found_span.text(source), "not" | "(") {
        let diagnostic = Diagnostic::error(
            codes::SYNTAX_ERROR,
            format!("expected a clock after `when`, found {found_text}"),
            found_span,
        )
        .label("not a clock")
        .note("a clock is a variable `c`, `not c`, or `A(c)` for a value `A` of an enumeration");
        return match found_span.text(source) {
            "false" => diagnostic.help("for the steps where `c` is false, write `not c`"),
            "true" => diagnostic.help("for the steps where `c` is true, write `c`"),
            _ => diagnostic,
        };
    }

    match kind {
        Kind::Missing => {
            let Some(insert_at) = tokens.last_before(found_span.start) else {
                return Diagnostic::error(
                    codes::SYNTAX_ERROR,
                    format!("expected {expected}, found {found_text}"),
                    found_span,
                )
                .label(format!("expected {expected}"));
            };
            let insert_at = Span::new(insert_at, insert_at);
            let mut diagnostic = Diagnostic::error(
                codes::SYNTAX_ERROR,
                format!("expected {expected}, found {found_text}"),
                insert_at,
            )
            .label(format!("expected {expected}"))
            .secondary(found_span, "unexpected token");
            // Only a single literal token can be offered as a fix.
            if let Some(token) = expected
                .strip_prefix('`')
                .and_then(|rest| rest.strip_suffix('`'))
                .filter(|token| !token.contains('`'))
            {
                // A keyword after a token needs a space between them.
                let text = if token.starts_with(|c: char| c.is_ascii_alphabetic()) {
                    format!(" {token}")
                } else {
                    token.to_owned()
                };
                diagnostic = diagnostic.suggest(format!("add `{token}`"), insert_at, text);
            }
            diagnostic
        }
        // Whether the parser will skip the token or not makes no difference to
        // the reader, so both cases read the same.
        Kind::Mismatched | Kind::Extraneous => {
            let diagnostic = Diagnostic::error(
                codes::SYNTAX_ERROR,
                format!("expected {expected}, found {found_text}"),
                found_span,
            )
            .label(format!("expected {expected}"));
            if found_span.text(source) == "enum" && expected == "a type" {
                return diagnostic
                    .note("an enumeration can only be the definition of a named type")
                    .help("declare it with `type name = enum { ... };`, and write `name` here");
            }
            if found_span.text(source).starts_with("(*@contract")
                || found_span.text(source).starts_with("/*@contract")
            {
                return diagnostic.note(
                    "a contract comes right after the node's signature, before its local variables",
                );
            }
            // Inside `merge c (...)`, before the next `;`.
            let before = &source[..found_span.start];
            let in_merge = before
                .rfind("merge")
                .is_some_and(|at| !before[at..].contains(';'));
            if expected == "`->`" && in_merge {
                return diagnostic
                    .note(
                        "a case of `merge c (...) (...)` is a value of `c`, `->` and an expression",
                    )
                    .help("write `merge c (true -> a) (false -> b)`, or `merge(c; a; b)`");
            }
            // `check invariant reachable p;`: one or the other.
            if found_span.text(source) == "reachable"
                && source[..found_span.start].trim_end().ends_with("invariant")
            {
                let invariant = source[..found_span.start].trim_end().len() - "invariant".len();
                return diagnostic
                    .note("a property is an invariant or a reachability property, not both")
                    .suggest(
                        "look for the expression",
                        Span::new(invariant, found_span.start),
                        "",
                    );
            }
            // Where a name could stand, a clock keyword was meant as one.
            if KEYWORDS.contains(&found_span.text(source)) && expected.contains("identifier") {
                return diagnostic
                    .note(format!("`{}` is a keyword", found_span.text(source)))
                    .help("choose another name");
            }
            if RESERVED.contains(&found_span.text(source)) {
                return diagnostic
                    .note(format!(
                        "`{}` is a keyword of Kind 2, for a feature that this dialect does not have yet",
                        found_span.text(source)
                    ))
                    .help("choose another name");
            }
            // `(e : T | p)`: inside an ascription, after its `:`.
            let in_ascription = before
                .rfind('(')
                .is_some_and(|at| before[at..].contains(':') && !before[at..].contains(')'));
            if found_span.text(source) == "|" && expected.contains("`)`") && in_ascription {
                return diagnostic
                    .note("as in Kind 2, `x: T | p` refines the type of a declared variable only")
                    .help("write the type of an ascription as `subtype { v: T | p }`");
            }
            if expected == "`int`" && source[..found_span.start].trim_end().ends_with("of") {
                return diagnostic.note("as in Kind 2, a subrange is a range of `int` only");
            }
            if ["struct", "{"].contains(&found_span.text(source)) && expected == "a type" {
                return diagnostic
                    .note("a record type can only be the definition of a named type")
                    .help("declare it with `type name = struct { ... };`, and write `name` here");
            }
            match misspelled_keyword(found_span.text(source), expected_names) {
                Some(keyword) => diagnostic.suggest(
                    format!("there is a keyword `{keyword}` with a similar name"),
                    found_span,
                    keyword,
                ),
                None => diagnostic,
            }
        }
        Kind::NoAlternative => Diagnostic::error(
            codes::SYNTAX_ERROR,
            format!("unexpected {found_text}"),
            found_span,
        )
        .label("not expected here"),
    }
}

/// The expected keyword that `found` is most likely a misspelling of.
fn misspelled_keyword<'a>(found: &str, expected_names: &'a [String]) -> Option<&'a str> {
    if found.is_empty() || !found.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    // A keyword in the wrong place is no misspelling: `if then` lacks a
    // condition, it does not mean `if when`.
    let quoted = format!("'{found}'");
    if crate::generated::kind2parser::_LITERAL_NAMES
        .iter()
        .flatten()
        .any(|literal| *literal == quoted)
    {
        return None;
    }
    expected_names
        .iter()
        .filter_map(|name| name.strip_prefix('\'')?.strip_suffix('\''))
        .filter(|keyword| keyword.chars().all(|c| c.is_ascii_alphabetic()))
        // One edit for short keywords, two for longer ones: `nod`, `retruns`.
        .map(|keyword| (edit_distance(found, keyword), keyword))
        .filter(|(distance, keyword)| *distance <= if keyword.len() > 4 { 2 } else { 1 })
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, keyword)| keyword)
}

/// The number of single-character insertions, deletions, substitutions and
/// swaps of neighbours that turn `a` into `b`.
fn edit_distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut rows = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in rows.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in rows[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let substitution = rows[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
            let mut best = substitution.min(rows[i - 1][j] + 1).min(rows[i][j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = best;
        }
    }
    rows[a.len()][b.len()]
}

/// A set of tokens that is better named than spelled out.
struct Group {
    description: &'static str,
    /// All of these must be expected for the group to apply.
    required: &'static [&'static str],
    /// These belong to the group as well, where a dialect has them.
    optional: &'static [&'static str],
}

/// Token names are ANTLR display names. Larger groups come first, because
/// `int`, `real` and identifiers belong to more than one.
const GROUPS: &[Group] = &[
    Group {
        description: "an expression",
        required: &[
            "'('", "'-'", "'pre'", "'int'", "'real'", "'not'", "'if'", "BOOL", "IDENT", "REAL",
            "INT",
        ],
        // A conversion to a machine integer, `int8 e`; an array, `[a, b]`;
        // a record without its type's name, which is reported; a mode, `::m`;
        // the clocks, and `current`, which is reported.
        optional: &[
            "MACHINE_TYPE",
            "'['",
            "'''",
            "'{'",
            "'::'",
            "'merge'",
            "'condact'",
            "'current'",
            "'when'",
            "'any'",
            "'choose'",
        ],
    },
    Group {
        description: "a type",
        required: &["'bool'", "'int'", "'real'", "IDENT"],
        // `[int, bool]`: a tuple.
        optional: &["MACHINE_TYPE", "'subrange'", "'subtype'", "'['"],
    },
    Group {
        description: "an operator",
        required: &[
            "'*'", "'/'", "'div'", "'mod'", "'+'", "'-'", "'='", "'<>'", "'<'", "'<='", "'>'",
            "'>='", "'and'", "'or'", "'xor'", "'=>'", "'->'", "'fby'",
        ],
        optional: &[
            "'lsh'", "'rsh'", "'^'", "'['", "AND_THEN", "OR_ELSE", "'when'", "'&&'", "'||'",
            "'==>'",
        ],
    },
    Group {
        description: "an equation",
        required: &["'('", "IDENT", "'assert'"],
        // Kind 2's blocks of equations.
        optional: &[
            "'if'",
            "'when'",
            "'cond'",
            "'frame'",
            "'check'",
            "PROPERTY",
            "MAIN",
            "PROPERTY_BLOCK",
            "MAIN_BLOCK",
        ],
    },
    Group {
        description: "a declaration",
        required: &["'const'", "'type'", "'node'", "'function'"],
        optional: &[
            "INCLUDE",
            "'contract'",
            "'param'",
            "'opaque'",
            "'transparent'",
        ],
    },
];

/// Whether parsing should not resume at this token after an error.
///
/// A token that can start or continue an expression says little about where
/// the broken construct ends: the parser would resume in the middle of it.
/// Nor does `opaque` in `node opaque(...)`, taken for a name: the declaration
/// resumes at the next `node`.
pub(super) fn is_weak_resume_point(display_name: &str) -> bool {
    let (expression, operator) = (&GROUPS[0], &GROUPS[2]);
    [expression, operator].iter().any(|group| {
        group.required.contains(&display_name) || group.optional.contains(&display_name)
    }) || FOREIGN.contains(&display_name)
        || ["'opaque'", "'transparent'"].contains(&display_name)
}

/// Keywords that a reader may take for names.
const KEYWORDS: &[&str] = &[
    "when",
    "current",
    "condact",
    "activate",
    "restart",
    "every",
    "merge",
    "initial",
    "default",
    "param",
    "invariant",
    "reachable",
    "provided",
    "from",
    "within",
    "at",
    "opaque",
    "transparent",
    "assumption_vars",
];

/// The words of the `RESERVED` token in `Kind2.g4`.
const RESERVED: &[&str] = &[
    "in", "forall", "exists", "uint", "sint", "history", "map", "set",
];

/// The words that may end a property before its `;`.
const ENDINGS: &[&str] = &["'at'", "'from'", "'within'", "'provided'"];

/// Operators that the grammar accepts only to report them (see `lower.rs`).
/// They must never be offered as something the parser expected.
const FOREIGN: &[&str] = &["'=='", "'!='", "'!'", "':='", "'with'"];

/// Words a set of expected tokens: "`;`", "`,` or `:`", "one of `)`, `;`, or
/// an operator".
fn describe_expected(names: &[String]) -> String {
    let mut names: Vec<&str> = names
        .iter()
        .map(String::as_str)
        .filter(|name| !FOREIGN.contains(name))
        .collect();
    // A property may end in a bound or a guard, but rarely does: where `;`
    // is expected, they are noise.
    if names.contains(&"';'") {
        names.retain(|name| !ENDINGS.contains(name));
    }

    let mut groups = Vec::new();
    for group in GROUPS {
        if group.required.iter().all(|member| names.contains(member)) {
            names.retain(|name| !group.required.contains(name) && !group.optional.contains(name));
            groups.push(group.description.to_owned());
        }
    }

    // Literal tokens first, then kinds of token, then groups; "end of file"
    // reads best at the end.
    let at_end = names.contains(&"EOF");
    names.retain(|name| *name != "EOF");
    let (mut parts, mut kinds): (Vec<String>, Vec<String>) = names
        .into_iter()
        .map(describe_token)
        .partition(|part| part.starts_with('`'));
    parts.sort();
    kinds.sort();
    parts.extend(kinds);
    parts.extend(groups);
    if at_end {
        parts.push("end of file".to_owned());
    }

    match parts.as_slice() {
        [] => "something else".to_owned(),
        [only] => only.clone(),
        [first, second] => format!("{first} or {second}"),
        [init @ .., last] => format!("one of {}, or {last}", init.join(", ")),
    }
}

fn describe_token(name: &str) -> String {
    if let Some(literal) = name
        .strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''))
    {
        return format!("`{literal}`");
    }
    match name {
        "IDENT" => "an identifier".to_owned(),
        "INT" => "an integer".to_owned(),
        "REAL" => "a real number".to_owned(),
        "BOOL" => "`true` or `false`".to_owned(),
        "STRING" => "a string".to_owned(),
        "PROPERTY" => "`--%PROPERTY`".to_owned(),
        "MAIN" => "`--%MAIN`".to_owned(),
        other => other.to_owned(),
    }
}

/// Byte offset of a one-based line and a zero-based character column.
fn offset_of(source: &str, line: isize, column: isize) -> usize {
    let line_start = source
        .split_inclusive('\n')
        .take(usize::try_from(line - 1).unwrap_or(0))
        .map(str::len)
        .sum::<usize>()
        .min(source.len());
    let in_line = source[line_start..]
        .char_indices()
        .nth(usize::try_from(column).unwrap_or(0))
        .map_or(source.len() - line_start, |(i, _)| i);
    line_start + in_line
}
