use lustre_parser::ast::{
    Bound, Clock, ClockValue, ContractItem, Declaration, Expr, ExprKind, Item, MachineType, Node,
    NodeKind, Program, PropertyKind, TypeKind, UnaryOp, VarDecl,
};
use lustre_parser::{Dialect, Parsed, Severity, Span, parse};

const COUNTER: &str = include_str!("data/counter.lus");

fn parse_ok(source: &str) -> Parsed {
    let parsed = parse(source, Dialect::Kind2);
    assert_eq!(parsed.diagnostics, [], "unexpected diagnostics");
    parsed
}

fn nodes(program: &Program) -> Vec<&Node> {
    program.nodes().collect()
}

/// Parses `expr` as the right-hand side of an equation and prints its tree.
fn tree_of(expr: &str) -> String {
    let source = format!("node n(a, b, c: int) returns (x: int); let x = {expr}; tel");
    let parsed = parse_ok(&source);
    match &nodes(&parsed.program)[0].body[0] {
        Item::Equation(equation) => sexp(&equation.rhs),
        other => panic!("expected an equation, got {other:?}"),
    }
}

fn sexp(expr: &Expr) -> String {
    match &expr.kind {
        ExprKind::Bool(value) => value.to_string(),
        ExprKind::Int(text) | ExprKind::Real(text) | ExprKind::Name(text) => text.clone(),
        ExprKind::Unary {
            op: UnaryOp::ToMachine(machine),
            operand,
            ..
        } => format!("({machine} {})", sexp(operand)),
        ExprKind::Unary { op, operand, .. } => format!("({op:?} {})", sexp(operand)),
        ExprKind::Binary { op, lhs, rhs, .. } => format!("({op:?} {} {})", sexp(lhs), sexp(rhs)),
        ExprKind::If {
            condition,
            then_branch,
            else_branch,
            lazy,
        } => format!(
            "({} {} {} {})",
            if *lazy { "LazyIf" } else { "If" },
            sexp(condition),
            sexp(then_branch),
            sexp(else_branch)
        ),
        ExprKind::Call {
            callee,
            args,
            clock,
        } => {
            let args: Vec<String> = args.iter().map(sexp).collect();
            let call = format!("({} {})", callee.name, args.join(" "));
            let Some(clock) = clock else {
                return call;
            };
            let part = |word: &str, expr: &Option<Expr>| {
                expr.as_ref()
                    .map(|expr| format!(" {word} {}", sexp(expr)))
                    .unwrap_or_default()
            };
            let defaults = clock
                .defaults
                .as_ref()
                .map(|defaults| {
                    let defaults: Vec<String> = defaults.iter().map(sexp).collect();
                    format!(" default {}", defaults.join(" "))
                })
                .unwrap_or_default();
            format!(
                "({:?}{}{}{defaults} {call})",
                clock.form,
                part("every", &clock.every),
                part("restart", &clock.restart)
            )
        }
        ExprKind::When { expr, clock } => format!("(When {} {})", sexp(expr), clock_text(clock)),
        ExprKind::Merge { on, cases } => {
            let cases: Vec<String> = cases
                .iter()
                .map(|case| format!("{}:{}", value_text(&case.label), sexp(&case.expr)))
                .collect();
            format!("(Merge {} {})", on.name, cases.join(" "))
        }
        ExprKind::Tuple(elements) => {
            let elements: Vec<String> = elements.iter().map(sexp).collect();
            format!("(Tuple {})", elements.join(" "))
        }
        ExprKind::TupleValue(elements) => {
            let elements: Vec<String> = elements.iter().map(sexp).collect();
            format!("(TupleValue {})", elements.join(" "))
        }
        ExprKind::Update { value, assignments } => {
            let assignments: Vec<String> = assignments
                .iter()
                .map(|assignment| {
                    let target = match &assignment.target {
                        lustre_parser::ast::Target::Index(at) => sexp(at),
                        lustre_parser::ast::Target::Field(field) => format!(".{}", field.name),
                    };
                    format!("{target} := {}", sexp(&assignment.value))
                })
                .collect();
            format!("(Update {} {})", sexp(value), assignments.join("; "))
        }
        ExprKind::Array(elements) => {
            let elements: Vec<String> = elements.iter().map(sexp).collect();
            format!("[{}]", elements.join(" "))
        }
        ExprKind::Index { array, index } => format!("(Index {} {})", sexp(array), sexp(index)),
        ExprKind::Repeat { value, count } => format!("(Repeat {} {})", sexp(value), sexp(count)),
        ExprKind::Field { record, field } => format!("(Field {} {})", sexp(record), field.name),
        ExprKind::Record { name, fields } => {
            let fields: Vec<String> = fields
                .iter()
                .map(|(field, value)| format!("{}={}", field.name, sexp(value)))
                .collect();
            format!("({} {{{}}})", name.name, fields.join(" "))
        }
        ExprKind::ModeRef(path) => path.iter().map(|part| format!("::{}", part.name)).collect(),
        ExprKind::Any {
            choose,
            variable,
            ty,
            predicate,
        } => format!(
            "({} {}: {:?} | {})",
            if *choose { "Choose" } else { "Any" },
            variable.name,
            ty.kind,
            predicate
                .as_ref()
                .map_or("true".to_owned(), |predicate| sexp(predicate))
        ),
        ExprKind::Ascription { expr, ty } => format!("(: {} {:?})", sexp(expr), ty.kind),
        ExprKind::Error => "<error>".to_owned(),
    }
}

fn value_text(value: &ClockValue) -> String {
    match value {
        ClockValue::True => "true".to_owned(),
        ClockValue::False => "false".to_owned(),
        ClockValue::Variant(variant) => variant.name.clone(),
    }
}

fn clock_text(clock: &Clock) -> String {
    format!("{}({})", value_text(&clock.value), clock.name.name)
}

fn names(decls: &[VarDecl]) -> Vec<&str> {
    decls.iter().map(|decl| decl.name.name.as_str()).collect()
}

/// Names of the inputs, outputs and locals of `node`.
fn signature(node: &Node) -> [Vec<&str>; 3] {
    [
        names(&node.inputs),
        names(&node.outputs),
        names(&node.locals),
    ]
}

#[test]
fn parses_the_counter_example() {
    let parsed = parse_ok(COUNTER);
    let [counter, observer] = nodes(&parsed.program)[..] else {
        panic!("expected two nodes");
    };

    assert_eq!(counter.name.name, "counter");
    assert_eq!(counter.kind, NodeKind::Node);
    assert_eq!(
        signature(counter),
        [vec!["reset", "limit"], vec!["n", "at_limit"], vec!["prev"]]
    );
    assert_eq!(counter.inputs[0].ty.kind, TypeKind::Bool);
    assert_eq!(counter.inputs[1].ty.kind, TypeKind::Int);
    assert_eq!(counter.body.len(), 3);

    assert_eq!(observer.name.name, "observer");
    assert_eq!(
        signature(observer),
        [vec!["reset"], vec!["ok"], vec!["n", "full"]]
    );

    let Item::Equation(call) = &observer.body[0] else {
        panic!("expected an equation");
    };
    let lhs: Vec<&str> = call.lhs.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(lhs, ["n", "full"]);
    assert_eq!(sexp(&call.rhs), "(counter reset 10)");
}

#[test]
fn spans_point_at_the_source() {
    let parsed = parse_ok(COUNTER);
    let counter = nodes(&parsed.program)[0];

    assert_eq!(counter.name.span.text(COUNTER), "counter");
    assert_eq!(counter.name.span.line_col(COUNTER), (2, 6));
    assert!(counter.span.text(COUNTER).starts_with("node counter("));
    assert!(counter.span.text(COUNTER).ends_with("tel"));

    let Item::Equation(first) = &counter.body[0] else {
        panic!("expected an equation");
    };
    assert_eq!(first.span.text(COUNTER), "prev = 0 -> pre n;");
    assert_eq!(first.rhs.span.text(COUNTER), "0 -> pre n");
}

#[test]
fn kind2_properties_extend_the_core_grammar() {
    let parsed = parse_ok(COUNTER);
    let properties: Vec<String> = nodes(&parsed.program)[1]
        .body
        .iter()
        .filter_map(|item| match item {
            Item::Property(property) => Some(sexp(&property.expr)),
            _ => None,
        })
        .collect();

    // `check e;` is a new parser rule; `--%PROPERTY e;` also needs a lexer
    // rule that overrides the core's line comment.
    assert_eq!(properties, ["ok", "(Or (Not reset) (Eq n 0))"]);
}

#[test]
fn operator_precedence_and_associativity() {
    assert_eq!(tree_of("a + b * c"), "(Add a (Mul b c))");
    assert_eq!(tree_of("a - b - c"), "(Sub (Sub a b) c)");
    assert_eq!(tree_of("a -> b -> c"), "(Arrow a (Arrow b c))");
    assert_eq!(tree_of("0 -> pre a + 1"), "(Arrow 0 (Add (Pre a) 1))");
    assert_eq!(tree_of("(a + b) * c"), "(Mul (Add a b) c)");
    assert_eq!(tree_of("a div b mod c"), "(Mod (IntDiv a b) c)");
    assert_eq!(
        tree_of("if a > b then a else b + 1"),
        "(If (Gt a b) a (Add b 1))"
    );
}

/// The two places where Kind 2 deviates from Lustre V4. Both change what a
/// program computes, so they are pinned here. Checked against Kind 2 3.0.0
/// (unary minus) and its development branch (`fby`).
#[test]
fn clocks_parse_as_in_kind2() {
    // `when` binds loosest of all.
    assert_eq!(
        tree_of("merge(c; a + 1 when c; 0 -> b when not c)"),
        "(Merge c true:(When (Add a 1) true(c)) false:(When (Arrow 0 b) false(c)))"
    );
    assert_eq!(
        tree_of("merge c (A -> a when A(c)) (B -> b)"),
        "(Merge c A:(When a A(c)) B:b)"
    );
    assert_eq!(
        tree_of("(activate f every a > 0 initial default (1, 2))(b)"),
        "(Activate every (Gt a 0) default 1 2 (f b))"
    );
    assert_eq!(
        tree_of("(activate (restart f every c) every a)(b)"),
        "(Activate every a restart c (f b))"
    );
    assert_eq!(tree_of("(restart f every c)()"), "(Restart restart c (f ))");
    assert_eq!(
        tree_of("condact(a, f(b), 0)"),
        "(Condact every a default 0 (f b))"
    );
    // Kind 2's other spellings: the defaults as a list, a restart at the end,
    // and a restarted node in `condact`.
    assert_eq!(
        tree_of("(activate f every a initial default 1, 2 restart every c)(b)"),
        "(Activate every a restart c default 1 2 (f b))"
    );
    assert_eq!(
        tree_of("(activate f every a restart every c)(b)"),
        "(Activate every a restart c (f b))"
    );
    assert_eq!(
        tree_of("condact(a, (restart f every c)(b), 0)"),
        "(Condact every a restart c default 0 (f b))"
    );
    assert_eq!(
        messages(
            "node n(a, c: bool) returns (x: int); \
             let x = (activate (restart f every c) every a restart every c)(1); tel"
        ),
        ["the node is restarted twice"]
    );
}

/// Checked against Kind 2 3.0.0: `&&` and `||` are bitwise operators that
/// bind tighter than `*` and looser than the shifts; `==>` is `=>` and
/// `when c then a else b` is `if`, both lazy; `check invariant` is `check`.
#[test]
fn the_small_forms_of_kind2_parse_as_in_kind2() {
    assert_eq!(tree_of("a * b && c"), "(Mul a (BitAnd b c))");
    assert_eq!(tree_of("a + b || c"), "(Add a (BitOr b c))");
    assert_eq!(tree_of("a || b && c"), "(BitOr a (BitAnd b c))");
    assert_eq!(tree_of("a && b lsh c"), "(BitAnd a (Lsh b c))");
    assert_eq!(tree_of("!a && b"), "(BitAnd (BitNot a) b)");
    assert_eq!(
        tree_of("a ==> b ==> c"),
        "(LazyImplies a (LazyImplies b c))"
    );
    assert_eq!(tree_of("a or b ==> c"), "(LazyImplies (Or a b) c)");
    assert_eq!(
        tree_of("when a then b else c + 1"),
        "(LazyIf a b (Add c 1))"
    );
    // A `when` after it samples all of it, as after `if`.
    assert_eq!(
        tree_of("merge(c; when a then b else c when c; 0 when not c)"),
        "(Merge c true:(When (LazyIf a b c) true(c)) false:(When 0 false(c)))"
    );

    let parsed = parse_ok(
        "param k, j: int; node n(x: int) returns (y: int); \
         let y = x; check invariant \"named\" y = x; --%PROPERTY invariant y = x; tel",
    );
    let constants: Vec<(&str, bool)> = parsed
        .program
        .constants()
        .map(|constant| (constant.name.name.as_str(), constant.value.is_some()))
        .collect();
    assert_eq!(constants, [("k", false), ("j", false)]);
    let properties = nodes(&parsed.program)[0]
        .body
        .iter()
        .filter(|item| matches!(item, Item::Property(_)))
        .count();
    assert_eq!(properties, 2);
    assert_eq!(
        messages("param k: int = 3; node n(x: int) returns (y: int); let y = x; tel"),
        ["a `param` has no value"]
    );
}

#[test]
fn precedence_follows_kind2_where_it_differs_from_lustre_v4() {
    // Unary minus binds looser than `*`, `div` and `mod`: -(5 mod 3) = -2,
    // while (-5) mod 3 = 1.
    assert_eq!(tree_of("- a mod b"), "(Neg (Mod a b))");
    assert_eq!(tree_of("- a * b"), "(Neg (Mul a b))");
    assert_eq!(tree_of("- a + b"), "(Add (Neg a) b)");
    assert_eq!(tree_of("a * - b * c"), "(Mul a (Neg (Mul b c)))");
    assert_eq!(tree_of("a - - b"), "(Sub a (Neg b))");

    // `fby` binds tighter than the arithmetic operators.
    assert_eq!(tree_of("0 fby a + 1"), "(Add (Fby 0 a) 1)");
    assert_eq!(tree_of("2 fby a * b"), "(Mul (Fby 2 a) b)");
    assert_eq!(tree_of("a fby b fby c"), "(Fby a (Fby b c))");
    assert_eq!(tree_of("a fby b -> c"), "(Arrow (Fby a b) c)");
    assert_eq!(tree_of("pre a fby b"), "(Fby (Pre a) b)");
    assert_eq!(tree_of("- a fby b"), "(Neg (Fby a b))");
}

#[test]
fn boolean_operator_precedence() {
    let tree_of = |expr: &str| {
        let source = format!("node n(a, b, c: bool) returns (x: bool); let x = {expr}; tel");
        let parsed = parse_ok(&source);
        match &nodes(&parsed.program)[0].body[0] {
            Item::Equation(equation) => sexp(&equation.rhs),
            other => panic!("expected an equation, got {other:?}"),
        }
    };
    assert_eq!(tree_of("a or b and c"), "(Or a (And b c))");
    assert_eq!(tree_of("not a = b"), "(Eq (Not a) b)");
    assert_eq!(tree_of("a => b => c"), "(Implies a (Implies b c))");
    assert_eq!(tree_of("a and b => c or a"), "(Implies (And a b) (Or c a))");
    assert_eq!(tree_of("true -> false"), "(Arrow true false)");
}

#[test]
fn conversions_tuples_and_calls() {
    assert_eq!(tree_of("int 2.5 + a"), "(Add (ToInt 2.5) a)");
    assert_eq!(tree_of("f(real a, b)"), "(f (ToReal a) b)");
    assert_eq!(tree_of("f()"), "(f )");
    assert_eq!(
        tree_of("if a > 0 then (a, b) else (b, a)"),
        "(If (Gt a 0) (Tuple a b) (Tuple b a))"
    );
}

#[test]
fn declarations_of_the_core() {
    let source = r#"
include "lib.lus"

const
  limit: int = 10;
  pi: real = 3.14;
  low, high: real;

type speed = real;
type handle;
type a, b = int;

function double(x: speed) returns (y: speed);
let
  y = 2.0 * x;
tel

node clamp(x: int) returns (y: int);
const half: int = limit div 2;
var over: bool;
let
  assert x >= 0;
  over = x > half;
  y = if over then half else x;
tel
"#;
    let parsed = parse_ok(source);
    let summary: Vec<String> = parsed
        .program
        .declarations
        .iter()
        .map(|declaration| match declaration {
            Declaration::Include(include) => format!("include {}", include.path),
            Declaration::Const(constant) => format!(
                "const {}: {} = {}",
                constant.name.name,
                constant
                    .ty
                    .as_ref()
                    .map_or("?".to_owned(), |ty| format!("{:?}", ty.kind)),
                constant.value.as_ref().map_or("?".to_owned(), sexp),
            ),
            Declaration::Type(ty) => format!(
                "type {} = {}",
                ty.name.name,
                ty.definition
                    .as_ref()
                    .map_or("?".to_owned(), |ty| format!("{:?}", ty.kind)),
            ),
            Declaration::Node(node) => format!("{:?} {}", node.kind, node.name.name),
            Declaration::Contract(contract) => format!("contract {}", contract.name.name),
        })
        .collect();
    assert_eq!(
        summary,
        [
            "include lib.lus",
            "const limit: Int = 10",
            "const pi: Real = 3.14",
            "const low: Real = ?",
            "const high: Real = ?",
            "type speed = Real",
            "type handle = ?",
            "type a = Int",
            "type b = Int",
            "Function double",
            "Node clamp",
        ]
    );

    let double = nodes(&parsed.program)[0];
    assert_eq!(
        double.inputs[0].ty.kind,
        TypeKind::Named("speed".to_owned())
    );

    let clamp = nodes(&parsed.program)[1];
    assert_eq!(clamp.constants[0].name.name, "half");
    assert_eq!(names(&clamp.locals), ["over"]);
    assert!(matches!(clamp.body[0], Item::Assert(_)));
    assert_eq!(clamp.body.len(), 3);
}

/// Checked against Kind 2 3.0.0: an enumeration is the definition of a named
/// type, never a type written in place.
#[test]
fn enumerations_define_named_types() {
    let parsed = parse_ok("type color = enum { red, amber, green };");
    let Declaration::Type(ty) = &parsed.program.declarations[0] else {
        panic!("expected a type declaration");
    };
    let Some(TypeKind::Enum(variants)) = ty.definition.as_ref().map(|ty| &ty.kind) else {
        panic!("expected an enumeration, got {:?}", ty.definition);
    };
    let variants: Vec<&str> = variants.iter().map(|v| v.name.as_str()).collect();
    assert_eq!(variants, ["red", "amber", "green"]);

    assert_eq!(
        messages("node n(x: enum { red, green }) returns (y: bool); let y = true; tel"),
        ["expected a type, found `enum`"]
    );
    assert_eq!(
        messages("type a, b = enum { on, off };"),
        ["several types cannot share one enumeration"]
    );
}

/// Checked against Kind 2 3.0.0: a conversion to a machine integer reaches
/// as far right as it can, shifts bind tighter than `*`, and `!` tighter
/// than a shift.
#[test]
fn machine_integers_take_the_precedence_of_kind2() {
    assert_eq!(tree_of("int8 a + b"), "(int8 (Add a b))");
    assert_eq!(
        tree_of("(int8 a) + uint16 b * c"),
        "(Add (int8 a) (uint16 (Mul b c)))"
    );
    assert_eq!(tree_of("int8 a -> b"), "(int8 (Arrow a b))");
    assert_eq!(tree_of("a lsh b + c"), "(Add (Lsh a b) c)");
    assert_eq!(tree_of("a * b rsh c"), "(Mul a (Rsh b c))");
    assert_eq!(tree_of("!a lsh b"), "(Lsh (BitNot a) b)");
    assert_eq!(
        messages("node n(a: uint8) returns (x: uint8); let x = a lsh a lsh a; tel"),
        ["shifts do not chain"]
    );
    let parsed = parse_ok("node n(a: int8; b: uint64) returns (x: bool); let x = true; tel");
    let inputs: Vec<&TypeKind> = nodes(&parsed.program)[0]
        .inputs
        .iter()
        .map(|decl| &decl.ty.kind)
        .collect();
    assert_eq!(
        inputs,
        [
            &TypeKind::Machine(MachineType {
                signed: true,
                bits: 8
            }),
            &TypeKind::Machine(MachineType {
                signed: false,
                bits: 64
            }),
        ]
    );
}

/// Checked against Kind 2 3.0.0: indexing binds tightest, `^` tighter than
/// `*`, and `int^2^3` is an array of three `int^2`.
#[test]
fn arrays_take_the_precedence_of_kind2() {
    assert_eq!(tree_of("pre a[1]"), "(Pre (Index a 1))");
    assert_eq!(tree_of("a * b^2"), "(Mul a (Repeat b 2))");
    assert_eq!(tree_of("[a, b][c - 1]"), "(Index [a b] (Sub c 1))");
    assert_eq!(tree_of("f(a)[0]"), "(Index (f a) 0)");
    let parsed =
        parse_ok("node n(const k: int; a: int^2^3) returns (b: int^k); let b[i] = a[i][0]; tel");
    let node = nodes(&parsed.program)[0];
    let TypeKind::Array(inner, outer) = &node.inputs[1].ty.kind else {
        panic!("expected an array type");
    };
    assert_eq!(sexp(outer), "3");
    assert!(matches!(&inner.kind, TypeKind::Array(_, size) if sexp(size) == "2"));
    let Item::Equation(equation) = &node.body[0] else {
        panic!("expected an equation");
    };
    assert_eq!(names_of(&equation.lhs), ["b"]);
    assert_eq!(names_of(&equation.indices), ["i"]);
    assert_eq!(
        messages("node n(x: int) returns (a, b: int^2); let a[i], b[i] = (x, x); tel"),
        [
            "an indexed definition defines one array only",
            "an indexed definition defines one array only"
        ]
    );
}

/// Checked against Kind 2 3.0.0: a field binds as tightly as an index, a
/// record type is only the definition of a named type, with or without
/// `struct`, and a record value names its type.
#[test]
fn records_take_the_syntax_of_kind2() {
    assert_eq!(tree_of("pre a.x"), "(Pre (Field a x))");
    assert_eq!(
        tree_of("a[1].x.y[2]"),
        "(Index (Field (Field (Index a 1) x) y) 2)"
    );
    assert_eq!(tree_of("f(i).x + 1"), "(Add (Field (f i) x) 1)");
    assert_eq!(tree_of("p { y = b; x = 1; }"), "(p {y=b x=1})");
    assert_eq!(tree_of("p {}"), "(p {})");

    let parsed = parse_ok("type p = struct { x, y: int; b: bool }; type q = { };");
    let Declaration::Type(ty) = &parsed.program.declarations[0] else {
        panic!("expected a type declaration");
    };
    let Some(TypeKind::Record(fields)) = ty.definition.as_ref().map(|ty| &ty.kind) else {
        panic!("expected a record, got {:?}", ty.definition);
    };
    let fields: Vec<&str> = fields
        .iter()
        .map(|(field, _)| field.name.as_str())
        .collect();
    assert_eq!(fields, ["x", "y", "b"]);

    assert_eq!(
        messages("node n(x: struct { a: int }) returns (y: bool); let y = true; tel"),
        ["expected a type, found `struct`"]
    );
    assert_eq!(
        messages("node n(x: int) returns (y: int); let y = { a = x }.a; tel"),
        ["a record value needs the name of its type"]
    );
    assert_eq!(
        messages("node n(x: int) returns (y: int); let y = x with .a = 1; tel"),
        ["a value cannot be updated with `with`"]
    );
    assert_eq!(
        messages(
            "type p = struct { x: int }; node n(x: int) returns (y: p); let y = p { x = x, }; tel"
        ),
        ["expected `;` or `}`, found `,`"]
    );
}

/// Checked against Kind 2 3.0.0: a subrange is of `int` only, a side may be
/// left open with `*`, `subrange [0, 3] of int ^ 2` is an array of two
/// subranges, and `subrange` is a keyword.
#[test]
fn subranges_take_the_syntax_of_kind2() {
    let parsed = parse_ok(
        "node n(a: subrange [0, n + 1] of int; b: subrange [*, -1] of int; \
         c: subrange [0, 3] of int ^ 2) returns (y: int); let y = a; tel",
    );
    let node = nodes(&parsed.program)[0];
    let TypeKind::Subrange(Some(low), Some(high)) = &node.inputs[0].ty.kind else {
        panic!("expected a subrange, got {:?}", node.inputs[0].ty);
    };
    assert_eq!(
        (sexp(low), sexp(high)),
        ("0".to_owned(), "(Add n 1)".to_owned())
    );
    let TypeKind::Subrange(None, Some(high)) = &node.inputs[1].ty.kind else {
        panic!(
            "expected a subrange open below, got {:?}",
            node.inputs[1].ty
        );
    };
    assert_eq!(sexp(high), "(Neg 1)");
    let TypeKind::Array(element, _) = &node.inputs[2].ty.kind else {
        panic!("expected an array, got {:?}", node.inputs[2].ty);
    };
    assert!(matches!(element.kind, TypeKind::Subrange(..)));

    assert_eq!(
        messages("node n(x: subrange [0, 1] of real) returns (y: real); let y = x; tel"),
        ["expected `int`, found `real`"]
    );
    assert_eq!(
        messages("node n(subrange: int) returns (y: int); let y = 1; tel"),
        ["expected one of `)`, `const`, or an identifier, found `subrange`"]
    );
}

/// Checked against Kind 2 3.0.0: the three ways to write a contract, its
/// items, mode references, contracts of their own, and imported nodes.
#[test]
fn contracts_take_the_syntax_of_kind2() {
    use lustre_parser::ast::ContractItem;
    for (open, close) in [("(*@contract", "*)"), ("/*@contract", "*/"), ("con", "noc")] {
        let parsed = parse_ok(&format!(
            "node n(x: int) returns (y: int); {open} assume x > 0; guarantee y > 0; {close} \
             let y = x; tel"
        ));
        let contract = nodes(&parsed.program)[0]
            .contract
            .as_ref()
            .expect("a contract");
        assert_eq!(contract.items.len(), 2, "{open}");
    }

    let parsed = parse_ok(
        "contract spec(a: int) returns (b: int); \
         let mode up (require a > 0; ensure b > 0;); tel \
         node n(x: int) returns (y: int); \
         (*@contract var g: int = x - 1; const c = 2; weakly assume \"pos\" x > 0; \
           guarantee ::spec::up => y > g; import spec(x + c) returns (y); \
           mode m (require \"r\" x > 1; ensure y > 1;); *) \
         let y = x; tel \
         node imported f(x: int) returns (y: int);",
    );
    let contract = nodes(&parsed.program)[0]
        .contract
        .as_ref()
        .expect("a contract");
    let kinds: Vec<&str> = contract
        .items
        .iter()
        .map(|item| match item {
            ContractItem::Ghost(ghost) if ghost.constant => "const",
            ContractItem::Ghost(_) => "var",
            ContractItem::Assume(condition) if condition.weakly => "weakly assume",
            ContractItem::Assume(_) => "assume",
            ContractItem::Guarantee(_) => "guarantee",
            ContractItem::Mode(_) => "mode",
            ContractItem::Import(_) => "import",
            ContractItem::AssumptionVars(_) => "assumption_vars",
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "var",
            "const",
            "weakly assume",
            "guarantee",
            "import",
            "mode"
        ]
    );
    let ContractItem::Guarantee(guarantee) = &contract.items[3] else {
        panic!("expected a guarantee");
    };
    assert_eq!(sexp(&guarantee.expr), "(Implies ::spec::up (Gt y g))");
    let ContractItem::Import(import) = &contract.items[4] else {
        panic!("expected an import");
    };
    let arguments: Vec<String> = import.arguments.iter().map(sexp).collect();
    assert_eq!(
        (arguments, import.inputs),
        (vec!["(Add x c)".to_owned(), "y".to_owned()], 1)
    );
    let ContractItem::Mode(mode) = &contract.items[5] else {
        panic!("expected a mode");
    };
    assert_eq!(mode.requires[0].name.as_deref(), Some("r"));
    let imported = nodes(&parsed.program)[1];
    assert!(imported.imported && imported.body.is_empty());

    assert_eq!(
        messages("node n(x: int) returns (y: int); (*@contract promise y = x; *) let y = x; tel"),
        ["expected `assume`, `guarantee`, `mode`, `var`, `const` or `import`, found `promise`"]
    );
    assert_eq!(
        messages(
            "node n(x: int) returns (y: int); let y = x; tel node imported f(x: int) returns (y: int); let y = x; tel"
        ),
        ["the imported node `f` has a body"]
    );
}

/// Checked against Kind 2 3.0.0: `//` comments, annotations in block
/// comments, `and then` and `or else`, the words Kind 2 reserves, and
/// `include` as a name.
#[test]
fn the_lexical_forms_of_kind2() {
    let parsed = parse_ok(
        "node n(a, include: bool) returns (y: bool); // a comment\n\
         let y = a and then include or else a; (*%PROPERTY \"p\" y; *) (*!MAIN *) tel",
    );
    let node = nodes(&parsed.program)[0];
    assert!(node.is_main);
    assert_eq!(names(&node.inputs), ["a", "include"]);
    let Item::Equation(equation) = &node.body[0] else {
        panic!("expected an equation");
    };
    assert_eq!(sexp(&equation.rhs), "(OrElse (AndThen a include) a)");
    assert!(
        matches!(&node.body[1], Item::Property(property) if property.name.as_deref() == Some("p"))
    );
    assert_eq!(
        messages("node n(in: int) returns (y: int); let y = in; tel")[0],
        "expected one of `)`, `const`, or an identifier, found `in`"
    );
}

fn names_of(idents: &[lustre_parser::ast::Ident]) -> Vec<&str> {
    idents.iter().map(|ident| ident.name.as_str()).collect()
}

/// Kind 2 accepts a node without outputs; its properties are its purpose.
#[test]
fn a_node_may_have_no_outputs() {
    let parsed = parse_ok("node watch(a: int) returns (); let check a > 0; tel");
    assert_eq!(signature(nodes(&parsed.program)[0])[1], Vec::<&str>::new());
}

#[test]
fn comments_are_skipped() {
    let source = "\
-- line comment
(* block
   comment *)
/* C-style */
node n(a: int) returns (x: real); -- trailing
let
  x = 1.5e3; -- not a property: --%PROPERTY
tel
";
    let parsed = parse_ok(source);
    assert_eq!(nodes(&parsed.program)[0].body.len(), 1);
}

#[test]
fn reports_every_syntax_error_and_still_returns_a_program() {
    let source = "\
node counter(reset: bool) returns (n: int)
var prev int;
let
  prev = 0 -> pre n
  n = if reset then 0 else prev + 1;
tel
";
    let parsed = parse(source, Dialect::Kind2);
    assert!(parsed.has_errors());

    let found: Vec<(usize, usize, &str)> = parsed
        .diagnostics
        .iter()
        .map(|d| {
            let (line, column) = d.primary.span.line_col(source);
            (line, column, d.message.as_str())
        })
        .collect();
    assert_eq!(
        found,
        [
            (2, 10, "expected `,` or `:`, found `int`"),
            // Reported where the `;` belongs, not at the token after it.
            (4, 20, "expected `;`, found `n`"),
        ]
    );

    let counter = nodes(&parsed.program)[0];
    assert_eq!(counter.name.name, "counter");
    assert_eq!(counter.body.len(), 2);
}

#[test]
fn a_missing_token_is_reported_before_a_comment_not_after_it() {
    let source = "node n(a: int) returns (x: int);\nlet\n  x = a -- note\n  -- more\ntel\n";
    let parsed = parse(source, Dialect::Kind2);
    let [diagnostic] = parsed.diagnostics.as_slice() else {
        panic!("expected one diagnostic, got {:?}", parsed.diagnostics);
    };
    assert_eq!(diagnostic.primary.span.line_col(source), (3, 8));
    assert_eq!(diagnostic.suggestions[0].edits[0].replacement, ";");
}

#[test]
fn operators_from_other_languages_are_reported_and_understood() {
    let source = "node n(a, b: int) returns (x: bool); let x := a == b && !(a != b) || false; tel";
    let parsed = parse(source, Dialect::Kind2);

    let reported: Vec<(&str, &str)> = parsed
        .diagnostics
        .iter()
        .map(|d| {
            (
                d.primary.span.text(source),
                d.suggestions[0].edits[0].replacement.as_str(),
            )
        })
        .collect();
    assert_eq!(reported, [(":=", "="), ("==", "="), ("!=", "<>"),]);

    // `!`, `&&` and `||` are not reported here: they are Kind 2's bitwise
    // operators on machine integers, so only the typechecker can tell
    // whether they are a mistake. As in Kind 2, they bind tighter than `=`.
    let Item::Equation(equation) = &nodes(&parsed.program)[0].body[0] else {
        panic!("expected an equation");
    };
    assert_eq!(
        sexp(&equation.rhs),
        "(Eq a (BitOr (BitAnd b (BitNot (Ne a b))) false))"
    );
}

fn messages(source: &str) -> Vec<String> {
    parse(source, Dialect::Kind2)
        .diagnostics
        .iter()
        .map(|d| d.message.clone())
        .collect()
}

/// One mistake, one error: the parser must not report the remains of a broken
/// construct as further errors.
#[test]
fn one_mistake_gives_one_error() {
    let equation = |rhs: &str| {
        messages(&format!(
            "node n(a: int) returns (b, c: int);\nlet\n  b = {rhs};\n  c = a;\ntel\n"
        ))
    };
    assert_eq!(equation("a +"), ["expected an expression, found `;`"]);
    assert_eq!(
        equation("(a + ) * 2"),
        ["expected an expression, found `)`"]
    );
    assert_eq!(equation("a + * 2"), ["expected an expression, found `*`"]);
    assert_eq!(equation("f(a, )"), ["expected an expression, found `)`"]);
    assert_eq!(equation("a)"), ["expected `;`, found `)`"]);
    assert_eq!(equation("1 2"), ["expected `;`, found `2`"]);
    // A keyword is never dropped to make the next token fit.
    assert_eq!(
        equation("if then 1 else 2"),
        ["expected an expression, found `then`"]
    );
    assert_eq!(
        equation("if a then else 2"),
        ["expected an expression, found `else`"]
    );
    // The parser never sees unknown characters, so it must not complain about
    // the token after them.
    assert_eq!(equation("a ?? 1"), ["unknown character `?`"]);
}

/// A `;` ends a broken statement, and the statements after it are parsed
/// normally.
#[test]
fn parsing_resumes_after_the_semicolon_of_a_broken_statement() {
    let source =
        "node n(a: int) returns (b, c, d: int);\nlet\n  b + 1 = 2;\n  c = a;\n  d = ;\ntel\n";
    let parsed = parse(source, Dialect::Kind2);

    let found: Vec<(usize, &str)> = parsed
        .diagnostics
        .iter()
        .map(|d| (d.primary.span.line_col(source).0, d.message.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            (3, "expected one of `,`, `=`, or `[`, found `+`"),
            (5, "expected an expression, found `;`"),
        ]
    );

    let defined: Vec<&str> = nodes(&parsed.program)[0]
        .body
        .iter()
        .filter_map(|item| match item {
            Item::Equation(equation) => equation.lhs.first().map(|name| name.name.as_str()),
            _ => None,
        })
        .collect();
    assert!(defined.contains(&"c"), "the equation for `c` was lost");
}

/// Checked against Kind 2 3.0.0: `.5` and `1.e3` are reals, `1.` is not.
#[test]
fn real_literals_are_those_of_kind2() {
    assert_eq!(
        tree_of("int (.5 + 1.0 + 1.e3 + 2.5E-3 + 1e3)"),
        "(ToInt (Add (Add (Add (Add .5 1.0) 1.e3) 2.5E-3) 1e3))"
    );
    assert_eq!(
        messages("node n(a: int) returns (x: real); let x = 1.; tel"),
        ["a real number needs a digit after the point"]
    );
}

/// Checked against Kind 2 3.0.0: hexadecimal integers and reals, with a
/// lowercase `x` and `p`. The AST holds their exact decimal value.
#[test]
fn hexadecimal_numbers_are_those_of_kind2() {
    assert_eq!(tree_of("0x1F + 0xff"), "(Add 31 255)");
    assert_eq!(
        tree_of("int (0x1.8 + 0x.8 + 0x1. + 0x1p4 + 0x1.8p-1)"),
        "(ToInt (Add (Add (Add (Add 1.5 0.5) 1.0) 16.0) 0.75))"
    );
    // `e` is a digit, not an exponent.
    assert_eq!(tree_of("int 0x1.8e1"), "(ToInt 1.554931640625)");
    let program = "node n(a: int) returns (x: int); let x = NUMBER; tel";
    let messages_for = |number: &str| messages(&program.replace("NUMBER", number));
    assert_eq!(
        messages_for("0X1F"),
        ["a hexadecimal number starts with a lowercase `0x`"]
    );
    assert_eq!(
        messages_for("int 0x1.8P1"),
        ["the exponent of a hexadecimal number is written with a lowercase `p`"]
    );
    assert_eq!(
        messages_for("0x"),
        ["a hexadecimal number needs a digit after `0x`"]
    );
    assert_eq!(messages_for("0b101"), ["expected `;`, found `b101`"]);
}

/// The parser may let a token pass at an optional block and fail on it later.
/// The error must name what was expected where it failed, not what the
/// optional block before it would have taken.
#[test]
fn expectations_come_from_the_place_of_the_error() {
    assert_eq!(
        messages("node n(a: int) returns (x: int); var ; let x = a; tel"),
        ["expected `const` or an identifier, found `;`"]
    );
}

#[test]
fn constants_that_make_no_sense_are_rejected() {
    assert_eq!(
        messages("const a, b: int = 1;"),
        ["several constants cannot share one value"]
    );
    assert_eq!(
        messages("const c;"),
        ["constant `c` has neither a type nor a value"]
    );
}

/// Kind 2 rejects a constant without a type, globally and inside a node, so
/// the dialect does too. It is a fixed rule of the dialect, not a feature.
#[test]
fn kind2_requires_a_type_on_every_constant() {
    let source =
        "const limit = 10;\nnode n(x: int) returns (y: int);\nconst k = x;\nlet y = k; tel\n";
    let parsed = parse(source, Dialect::Kind2);

    let reported: Vec<(&str, Option<&str>)> = parsed
        .diagnostics
        .iter()
        .map(|d| {
            (
                d.message.as_str(),
                d.suggestions
                    .first()
                    .map(|fix| fix.edits[0].replacement.as_str()),
            )
        })
        .collect();
    assert_eq!(
        reported,
        [
            // A literal shows its type, so the fix can name it.
            ("constant `limit` has no type", Some(": int")),
            ("constant `k` has no type", None),
        ]
    );
    // The constants are still in the tree, so later stages can go on.
    assert_eq!(parsed.program.constants().count(), 1);
    assert_eq!(nodes(&parsed.program)[0].constants.len(), 1);
}

#[test]
fn kind2_wants_the_type_keyword_before_each_declaration() {
    let source = "type\n  speed = real;\n  handle;\n";
    let parsed = parse(source, Dialect::Kind2);
    let [diagnostic] = parsed.diagnostics.as_slice() else {
        panic!("expected one diagnostic, got {:?}", parsed.diagnostics);
    };
    assert_eq!(diagnostic.primary.span.text(source), "handle");
    assert_eq!(diagnostic.suggestions[0].edits[0].replacement, "type ");
    // Both types are still declared.
    assert_eq!(parsed.program.declarations.len(), 2);
}

#[test]
fn spans_are_byte_offsets_when_the_source_is_not_ascii() {
    let source = "-- Zähler\nnode n(a: int) returns (x: int); let (* é *) x = a ? 1; tel\n";
    let parsed = parse(source, Dialect::Kind2);

    let name = &nodes(&parsed.program)[0].name;
    assert_eq!(name.span.text(source), "n");
    assert_eq!(name.span.line_col(source), (2, 6));

    // `?` is not a token, so this error comes from the lexer.
    let [diagnostic] = parsed.diagnostics.as_slice() else {
        panic!("expected one diagnostic, got {:?}", parsed.diagnostics);
    };
    assert_eq!(diagnostic.primary.span.text(source), "?");
}

#[test]
fn empty_input_is_an_empty_program() {
    let parsed = parse_ok("");
    assert!(parsed.program.declarations.is_empty());
}

/// No stage reports a warning yet, so the rendering of one is pinned here.
#[test]
fn a_warning_renders_with_its_notes_and_help() {
    use lustre_parser::{Code, Diagnostic, Span, Style};

    let source = "node n(x: int) returns (y: int);\nlet\n  y = pre x;\ntel\n";
    let start = source.find("pre x").unwrap();
    let warning = Diagnostic::warning(
        Code("W9999"),
        "`pre x` has no value in the first step",
        Span::new(start, start + "pre x".len()),
    )
    .label("undefined in the first step")
    .note("a note")
    .help("give it an initial value: `0 -> pre x`");

    assert_eq!(
        warning.render("n.lus", source, Style::Plain),
        "\
warning[W9999]: `pre x` has no value in the first step
 --> n.lus:3:7
  |
3 |   y = pre x;
  |       ^^^^^ undefined in the first step
  |
  = note: a note
  = help: give it an initial value: `0 -> pre x`"
    );
}

/// Checked against Kind 2 3.0.0's lexer: `--%MAIN` and `--%PROPERTY` (also
/// with `!`) are annotations, and any other line that starts with `--%` is a
/// comment.
#[test]
fn kind2_annotations_and_the_comments_that_look_like_them() {
    let source = "\
node a(x: int) returns (y: int);
let
  y = x;
  --%MAIN;
  --%PROPERTY \"positive\" y >= 0;
  --!PROPERTY y = x;
  check \"named\" y = x;
  --%UNKNOWN annotation, so a comment
  --% also a comment
  --%PROPERTIES is not the keyword
  --%MAI
  --%
tel

node b(x: int) returns (y: int);
let
  y = x;
  --!MAIN : false;
tel
";
    let parsed = parse_ok(source);
    let [a, b] = nodes(&parsed.program)[..] else {
        panic!("expected two nodes");
    };
    assert!(a.is_main);
    assert!(!b.is_main);

    let names: Vec<Option<&str>> = a
        .body
        .iter()
        .filter_map(|item| match item {
            Item::Property(property) => Some(property.name.as_deref()),
            _ => None,
        })
        .collect();
    assert_eq!(names, [Some("positive"), None, Some("named")]);
}

#[test]
fn an_input_can_be_declared_constant() {
    let parsed =
        parse_ok("node n(x: int; const k, m: int) returns (y: int); let y = x + k + m; tel");
    let constant: Vec<bool> = nodes(&parsed.program)[0]
        .inputs
        .iter()
        .map(|input| input.constant)
        .collect();
    assert_eq!(constant, [false, true, true]);
}

/// The equations of a node's body, as `name = tree` lines.
fn equations_of(body: &str) -> Vec<String> {
    let source =
        format!("node n(c, d: bool; x: int) returns (y, z: int); var a: int^3; let {body} tel");
    let parsed = parse(&source, Dialect::Kind2);
    let errors: Vec<&str> = parsed
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.message.as_str())
        .collect();
    assert_eq!(errors, Vec::<&str>::new(), "{body}");
    nodes(&parsed.program)[0]
        .body
        .iter()
        .filter_map(|item| match item {
            Item::Equation(equation) => Some(format!(
                "{}{} = {}",
                equation
                    .lhs
                    .iter()
                    .map(|name| name.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
                equation
                    .indices
                    .iter()
                    .map(|index| format!("[{}]", index.name))
                    .collect::<String>(),
                sexp(&equation.rhs)
            )),
            _ => None,
        })
        .collect()
}

/// Checked against Kind 2 3.0.0 (`lustreDesugarIfBlocks.ml`,
/// `lustreDesugarFrameBlocks.ml`, and traces of its interpreter): each block
/// becomes one equation per variable it defines.
#[test]
fn blocks_become_equations_as_in_kind2() {
    assert_eq!(
        equations_of("if c then y = x; z = 1; elsif d then y = 2; z = 2; else y = 0; z = 3; fi"),
        ["y = (If c x (If d 2 0))", "z = (If c 1 (If d 2 3))",]
    );
    // `when` and `cond` blocks are lazy.
    assert_eq!(
        equations_of("cond | c: y = 1; | d: y = 2; otherwise: y = x; end z = 0;"),
        ["y = (LazyIf c 1 (LazyIf d 2 x))", "z = 0"]
    );
    // In a frame, an undefined branch keeps the value: from the
    // initialization in the first step, and `pre` after.
    assert_eq!(
        equations_of("frame (y, z) y = 0; let if c then y = x; fi tel"),
        ["y = (If c x (Arrow 0 (Pre y)))", "z = (Pre z)"]
    );
    // A variable that the body defines directly ignores its initialization.
    assert_eq!(
        equations_of("frame (y) y = 0; let y = x; tel z = 0;"),
        ["y = x", "z = 0"]
    );
    // Tuples are split; the outputs of a call come from new local variables.
    assert_eq!(
        equations_of("if c then y, z = (x, 1); else y, z = f(x); fi"),
        ["y = (If c x y~1)", "z = (If c 1 z~1)", "y~1, z~1 = (f x)"]
    );
    // Arrays: the branches agree on the index variables.
    assert_eq!(
        equations_of("if c then a[i] = i + x; else a[j] = j * 2; fi y = 0; z = 0;"),
        ["a[i] = (If c (Add i x) (Mul i 2))", "y = 0", "z = 0"]
    );
}

#[test]
fn blocks_break_the_rules_of_kind2() {
    let errors = |body: &str| {
        messages(&format!(
            "node n(c, d: bool; x: int) returns (y, z: int); let {body} tel"
        ))
    };
    assert_eq!(
        errors("if c then y = 1; fi z = 0;"),
        ["`y` must be defined in every branch, also an implicit `else`"]
    );
    assert_eq!(
        errors("when c then y = 1; z = 1; else y = 2; end"),
        ["`z` must be defined in every branch of a `when` block"]
    );
    assert_eq!(
        errors("if c then y = 1; assert x > 0; else y = 2; fi z = 0;"),
        ["an assertion cannot be in an `if` block"]
    );
    assert_eq!(
        errors("when c then if d then y = 1; else y = 2; fi else y = 3; end z = 0;"),
        ["an `if` block cannot be in a `when` block"]
    );
    assert_eq!(
        errors("frame (y) y = pre x; let y = 1; tel z = 0;"),
        ["the initialization of a frame has no state"]
    );
    assert_eq!(
        errors("frame (y) let y = 1; z = 2; tel"),
        ["`z` is defined in the frame, but not in its header"]
    );
    assert_eq!(
        messages("function f(c: bool) returns (y: int); let frame (y) let y = 1; tel tel"),
        ["a function has no frame block"]
    );
}

/// Checked against Kind 2 3.0.0: `subtype { v: T | p }` anywhere a type
/// stands, and `x: T | p` for one variable.
#[test]
fn refinement_types_parse_as_in_kind2() {
    let parsed = parse_ok(
        "type Pos = subtype { v: int | v > 0 }; \
         node n(x: int | x > 0; y: subtype { w: Pos | w < 10 }) returns (z: int); \
         let z = x; tel",
    );
    let inputs: Vec<String> = nodes(&parsed.program)[0]
        .inputs
        .iter()
        .map(|decl| match &decl.ty.kind {
            TypeKind::Refinement {
                variable,
                base,
                predicate,
            } => format!("{}: {:?} | {}", variable.name, base.kind, sexp(predicate)),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(
        inputs,
        ["x: Int | (Gt x 0)", "w: Named(\"Pos\") | (Lt w 10)"]
    );
    assert_eq!(
        messages("node n(x, y: int | x > 0) returns (z: int); let z = x; tel"),
        ["`x: T | p` refines the type of one variable"]
    );
}

#[test]
fn any_choose_and_ascriptions_parse_as_in_kind2() {
    assert_eq!(tree_of("any { v: int | v > a }"), "(Any v: Int | (Gt v a))");
    assert_eq!(
        tree_of("choose { v: int | v < b } + 1"),
        "(Add (Choose v: Int | (Lt v b)) 1)"
    );
    // `any@<T>` takes the variable and the predicate of a refinement type.
    assert_eq!(tree_of("any@<int>"), "(Any _: Int | true)");
    assert_eq!(
        tree_of("choose@<subtype { w: int | w > 5 }>"),
        "(Choose w: Int | (Gt w 5))"
    );
    assert_eq!(tree_of("(a + b : int)"), "(: (Add a b) Int)");
    // Parentheses without a type stay what they were.
    assert_eq!(tree_of("(a + b) * c"), "(Mul (Add a b) c)");
}

#[test]
fn reachability_properties_parse_as_in_kind2() {
    let source = "
node n(x: int) returns (y: int);
let
  y = x;
  check reachable y = 2;
  check reachable \"r\" y = 3 from 2 within 8;
  --%PROPERTY reachable y = 4 at 3;
  (*%PROPERTY reachable y = 5 within 6; *)
  check \"p\" y > 0 provided x > 0;
tel
";
    let parsed = parse_ok(source);
    let properties: Vec<(Option<&str>, PropertyKind, String)> = nodes(&parsed.program)[0]
        .body
        .iter()
        .filter_map(|item| match item {
            Item::Property(property) => Some((
                property.name.as_deref(),
                match property.kind {
                    // The place of a bound is checked apart.
                    PropertyKind::Reachable(Some(bound)) => PropertyKind::Reachable(Some(Bound {
                        span: Span::new(0, 0),
                        ..bound
                    })),
                    kind => kind,
                },
                sexp(&property.expr),
            )),
            _ => None,
        })
        .collect();
    let bound = |first, last| {
        PropertyKind::Reachable(Some(Bound {
            first,
            last,
            span: Span::new(0, 0),
        }))
    };
    assert_eq!(
        properties,
        [
            (None, PropertyKind::Reachable(None), "(Eq y 2)".to_owned()),
            (Some("r"), bound(2, Some(8)), "(Eq y 3)".to_owned()),
            (None, bound(3, Some(3)), "(Eq y 4)".to_owned()),
            (None, bound(0, Some(6)), "(Eq y 5)".to_owned()),
            // As in Kind 2: `q => p`, and the guard `q`, at its own place.
            (
                Some("p"),
                PropertyKind::Invariant,
                "(Implies (Gt x 0) (Gt y 0))".to_owned()
            ),
            (Some("p"), PropertyKind::Guard, "(Gt x 0)".to_owned()),
        ]
    );
    let Item::Property(guard) = nodes(&parsed.program)[0].body.last().unwrap() else {
        panic!("expected a property");
    };
    assert_eq!(guard.span.text(source), "x > 0");
}

#[test]
fn opacity_and_assumption_vars_parse_as_in_kind2() {
    let source = "
opaque node f(x: int) returns (y: int);
(*@contract guarantee y >= x; assumption_vars x, y; *)
let y = x; tel
transparent function g(x: int) returns (y: int);
let y = x; tel
";
    let parsed = parse_ok(source);
    let opaque: Vec<bool> = nodes(&parsed.program)
        .iter()
        .map(|node| node.opaque)
        .collect();
    assert_eq!(opaque, [true, false]);
    let contract = nodes(&parsed.program)[0].contract.as_ref().unwrap();
    let names: Vec<&str> = contract
        .items
        .iter()
        .filter_map(|item| match item {
            ContractItem::AssumptionVars(vars) => Some(vars),
            _ => None,
        })
        .flat_map(|vars| vars.names.iter().map(|name| name.name.as_str()))
        .collect();
    assert_eq!(names, ["x", "y"]);
}

#[test]
fn tuples_and_updates_parse_as_in_kind2() {
    assert_eq!(tree_of("'(a, b + 1)"), "(TupleValue a (Add b 1))");
    assert_eq!(tree_of("t[0]"), "(Index t 0)");
    assert_eq!(tree_of("a[1 := x]"), "(Update a 1 := x)");
    // As parsed, the target of a record's update is an index too: only the
    // typechecker knows that `f` is a field.
    assert_eq!(tree_of("r[f := x; g := y]"), "(Update r f := x; g := y)");
    assert_eq!(tree_of("a[i := x][0]"), "(Index (Update a i := x) 0)");
    let parsed = parse_ok("node n(t: [int, bool^2]) returns (y: int); let y = t[0]; tel");
    let input = &nodes(&parsed.program)[0].inputs[0];
    let TypeKind::Tuple(elements) = &input.ty.kind else {
        panic!("expected a tuple type");
    };
    assert_eq!(elements.len(), 2);
}
