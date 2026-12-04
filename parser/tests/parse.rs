use lustre_parser::ast::{Expr, ExprKind, Item, Node, TypeKind, VarDecl};
use lustre_parser::{Dialect, Parsed, parse};

const COUNTER: &str = include_str!("data/counter.lus");

fn parse_ok(source: &str) -> Parsed {
    let parsed = parse(source, Dialect::Kind2);
    assert_eq!(parsed.diagnostics, [], "unexpected diagnostics");
    parsed
}

/// Parses `expr` as the right-hand side of an equation and prints its tree.
fn tree_of(expr: &str) -> String {
    let source = format!("node n(a, b, c: int) returns (x: int); let x = {expr}; tel");
    let parsed = parse_ok(&source);
    match &parsed.program.nodes[0].body[0] {
        Item::Equation(equation) => sexp(&equation.rhs),
        Item::Property(_) => panic!("expected an equation"),
    }
}

fn sexp(expr: &Expr) -> String {
    match &expr.kind {
        ExprKind::Bool(value) => value.to_string(),
        ExprKind::Int(text) | ExprKind::Real(text) | ExprKind::Name(text) => text.clone(),
        ExprKind::Unary { op, operand } => format!("({op:?} {})", sexp(operand)),
        ExprKind::Binary { op, lhs, rhs } => format!("({op:?} {} {})", sexp(lhs), sexp(rhs)),
        ExprKind::If {
            condition,
            then_branch,
            else_branch,
        } => format!(
            "(If {} {} {})",
            sexp(condition),
            sexp(then_branch),
            sexp(else_branch)
        ),
        ExprKind::Call { callee, args } => {
            let args: Vec<String> = args.iter().map(sexp).collect();
            format!("({} {})", callee.name, args.join(" "))
        }
        ExprKind::Error => "<error>".to_owned(),
    }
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
    let [counter, observer] = parsed.program.nodes.as_slice() else {
        panic!("expected two nodes, got {}", parsed.program.nodes.len());
    };

    assert_eq!(counter.name.name, "counter");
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
    let counter = &parsed.program.nodes[0];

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
    let properties: Vec<String> = parsed.program.nodes[1]
        .body
        .iter()
        .filter_map(|item| match item {
            Item::Property(property) => Some(sexp(&property.expr)),
            Item::Equation(_) => None,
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
    assert_eq!(tree_of("- a * b"), "(Mul (Neg a) b)");
    assert_eq!(tree_of("a -> b -> c"), "(Arrow a (Arrow b c))");
    assert_eq!(tree_of("0 -> pre a + 1"), "(Arrow 0 (Add (Pre a) 1))");
    assert_eq!(tree_of("(a + b) * c"), "(Mul (Add a b) c)");
    assert_eq!(tree_of("a div b mod c"), "(Mod (IntDiv a b) c)");
    assert_eq!(
        tree_of("if a > b then a else b + 1"),
        "(If (Gt a b) a (Add b 1))"
    );
}

#[test]
fn boolean_operator_precedence() {
    let tree_of = |expr: &str| {
        let source = format!("node n(a, b, c: bool) returns (x: bool); let x = {expr}; tel");
        let parsed = parse_ok(&source);
        match &parsed.program.nodes[0].body[0] {
            Item::Equation(equation) => sexp(&equation.rhs),
            Item::Property(_) => panic!("expected an equation"),
        }
    };
    assert_eq!(tree_of("a or b and c"), "(Or a (And b c))");
    assert_eq!(tree_of("not a = b"), "(Eq (Not a) b)");
    assert_eq!(tree_of("a => b => c"), "(Implies a (Implies b c))");
    assert_eq!(tree_of("a and b => c or a"), "(Implies (And a b) (Or c a))");
    assert_eq!(tree_of("true -> false"), "(Arrow true false)");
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
    assert_eq!(parsed.program.nodes[0].body.len(), 1);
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
            let (line, column) = d.span.line_col(source);
            (line, column, d.span.text(source))
        })
        .collect();
    // A missing `:` in the declaration, and a missing `;` before `n`.
    assert_eq!(found, [(2, 10, "int"), (5, 3, "n")]);

    let counter = &parsed.program.nodes[0];
    assert_eq!(counter.name.name, "counter");
    assert_eq!(counter.body.len(), 2);
}

#[test]
fn spans_are_byte_offsets_when_the_source_is_not_ascii() {
    let source = "-- Zähler\nnode n(a: int) returns (x: int); let (* é *) x = a ? 1; tel\n";
    let parsed = parse(source, Dialect::Kind2);

    let name = &parsed.program.nodes[0].name;
    assert_eq!(name.span.text(source), "n");
    assert_eq!(name.span.line_col(source), (2, 6));

    // `?` is not a token, so this error comes from the lexer.
    let texts: Vec<&str> = parsed
        .diagnostics
        .iter()
        .map(|d| d.span.text(source))
        .collect();
    assert!(texts.contains(&"?"), "diagnostics cover: {texts:?}");
}

#[test]
fn empty_input_is_an_empty_program() {
    let parsed = parse_ok("");
    assert!(parsed.program.nodes.is_empty());
}
