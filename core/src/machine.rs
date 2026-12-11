//! The state machine that the prover checks, written to be read.
//!
//! The prover inlines every call and unrolls the node into positions (see
//! `encode`). This module takes the first two positions of that unrolling and
//! writes them with Lustre operators: the constraints of position 0 are the
//! initial states, and those of position 1 the transition. A variable `x` is
//! its value in a state, and `x'` its value in the next state. A variable of
//! a called node carries the name of its instance: `counter#1.n`.
//!
//! In the first step, `pre x` has no value; Lustre leaves it open, and so
//! does the prover. Each such value is an unknown of its own: `_pre1`.

#[cfg(feature = "report")]
use serde::Serialize;
#[cfg(feature = "typescript")]
use ts_rs::TS;

use std::collections::HashMap;

use lustre_parser::ast::{self, BinaryOp, ExprKind, UnaryOp};

use crate::encode::{Mode, System, Unrolling};
use crate::smt::Term;
use crate::value::Value;
use crate::{Analysis, Span};

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "report", derive(Serialize))]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct StateMachine {
    pub node: String,
    /// The calls below the node, each with variables of its own.
    pub instances: Vec<MachineInstance>,
    pub variables: Vec<MachineVariable>,
    /// What holds in every initial state.
    pub initial: Vec<String>,
    /// What holds between a state and the next one.
    pub transition: Vec<String>,
    pub properties: Vec<MachineProperty>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "report", derive(Serialize))]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct MachineInstance {
    /// The name its variables carry: `counter#1`.
    pub name: String,
    pub node: String,
    /// Where the call is written: `12:5`.
    pub call: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "report", derive(Serialize))]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "report", serde(rename_all = "camelCase"))]
pub struct MachineVariable {
    pub name: String,
    /// The Lustre type, such as `int`.
    #[cfg_attr(feature = "report", serde(rename = "type"))]
    #[cfg_attr(feature = "typescript", ts(rename = "type"))]
    pub ty: String,
    pub kind: VariableKind,
    /// For an unknown: the `pre` whose first value it is.
    pub note: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "report", derive(Serialize))]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "report", serde(rename_all = "camelCase"))]
pub enum VariableKind {
    Input,
    Output,
    Local,
    /// A global constant declared without a value.
    Constant,
    /// The value of a `pre` in the first step.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "report", derive(Serialize))]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct MachineProperty {
    /// Counted from 1, as in the SMT-LIB file.
    pub number: usize,
    pub name: Option<String>,
    /// The instance whose property it is, if not the node's own.
    pub instance: Option<String>,
    /// In an initial state.
    pub initial: String,
    /// In the state after a transition.
    pub after: String,
}

/// The state machine of `node`, with every call inlined.
pub fn state_machine(analysis: &Analysis, node: &str) -> Result<StateMachine, String> {
    if analysis.has_errors() {
        return Err("the program has errors".to_owned());
    }
    let system = System::new(analysis, node)?;
    if system.has_clocks() {
        return Err("the state machine does not show activated or restarted nodes yet".to_owned());
    }
    let mut run = Unrolling::new(&system, Mode::Initial);
    let first = run.position(0)?;
    let initially: Vec<Term> = (0..system.properties.len())
        .map(|index| run.property(index, 0))
        .collect::<Result<_, _>>()?;
    let mut unknowns = first.declarations.clone();
    unknowns.extend(run.take_pending());
    let next = run.position(1)?;
    let afterwards: Vec<Term> = (0..system.properties.len())
        .map(|index| run.property(index, 1))
        .collect::<Result<_, _>>()?;

    let mut names = Names::default();
    let mut machine = StateMachine {
        node: node.to_owned(),
        instances: Vec::new(),
        variables: Vec::new(),
        initial: Vec::new(),
        transition: Vec::new(),
        properties: Vec::new(),
    };

    // The instances and their variables, in the order of the prover.
    let mut prefixes: HashMap<&str, String> = HashMap::new();
    let types = &analysis.symbols.variables;
    let instances = instance_names(system.instances().map(|(path, _)| path));
    for ((path, instance_node), name) in system.instances().zip(instances) {
        let prefix = match path.rsplit_once('/') {
            None => String::new(),
            Some((_, call)) => {
                let (callee, start) = call.rsplit_once('@').unwrap_or((call, "0"));
                let start = start.parse().unwrap_or(0);
                let location = analysis.sources.locate(Span::new(start, start));
                let (line, column) = (location.line, location.column);
                machine.instances.push(MachineInstance {
                    name: name.clone(),
                    node: callee.to_owned(),
                    call: format!("{line}:{column}"),
                });
                format!("{name}.")
            }
        };
        let groups = [
            (&instance_node.inputs, VariableKind::Input),
            (&instance_node.outputs, VariableKind::Output),
            (&instance_node.locals, VariableKind::Local),
        ];
        for (decls, kind) in groups {
            for decl in decls {
                let variable = &decl.name.name;
                let display = format!("{prefix}{variable}");
                names.add(format!("{path}.{variable}"), display.clone());
                let ty = types
                    .get(&instance_node.name.name)
                    .and_then(|types| types.get(variable));
                machine.variables.push(MachineVariable {
                    name: display,
                    ty: ty.map_or_else(|| "?".to_owned(), ToString::to_string),
                    kind,
                    note: None,
                });
            }
        }
        prefixes.insert(path, prefix);
    }
    for (name, solver_name, _) in system.free_constants() {
        names.solver.insert(solver_name, name.clone());
        let ty = analysis.symbols.constants.get(&name);
        machine.variables.push(MachineVariable {
            name,
            ty: ty.map_or_else(|| "?".to_owned(), ToString::to_string),
            kind: VariableKind::Constant,
            note: None,
        });
    }
    for variant in analysis.symbols.variants.keys() {
        names
            .solver
            .insert(crate::smt::variant_symbol(variant), variant.clone());
    }

    // The values of `pre` in the first step: `path.pre@START#COMPONENT`.
    let mut unknown_count = 0;
    for (solver_name, sort) in &unknowns {
        let Some((path, rest)) = solver_name.split_once(".pre@") else {
            continue;
        };
        let start: usize = rest
            .split('#')
            .next()
            .and_then(|start| start.parse().ok())
            .unwrap_or(0);
        unknown_count += 1;
        let display = format!("_pre{unknown_count}");
        let text = system
            .instances()
            .find(|(instance, _)| *instance == path)
            .and_then(|(_, node)| delayed_at(node, start))
            .map_or_else(
                || "pre".to_owned(),
                |span| shorten(span.text(analysis.sources.text())),
            );
        let location = analysis.sources.locate(Span::new(start, start));
        let (line, column) = (location.line, location.column);
        let within = match prefixes
            .get(path)
            .map(|prefix| prefix.trim_end_matches('.'))
        {
            Some("") | None => String::new(),
            Some(instance) => format!(" in {instance}"),
        };
        names.solver.insert(solver_name.clone(), display.clone());
        machine.variables.push(MachineVariable {
            name: display,
            ty: sort_name(sort),
            kind: VariableKind::Unknown,
            note: Some(format!(
                "the value of `{text}` (at {line}:{column}{within}) in the first step, which is open"
            )),
        });
    }

    machine.initial = first
        .constraints
        .iter()
        .map(|term| names.constraint(term, 0))
        .collect();
    machine.transition = next
        .constraints
        .iter()
        .map(|term| names.constraint(term, 1))
        .collect();
    for (index, property) in system.properties.iter().enumerate() {
        machine.properties.push(MachineProperty {
            number: index + 1,
            name: property.name.clone(),
            instance: system
                .path_of(property)
                .and_then(|path| prefixes.get(path))
                .map(|prefix| prefix.trim_end_matches('.').to_owned()),
            initial: names.constraint(&initially[index], 0),
            after: names.constraint(&afterwards[index], 1),
        });
    }
    Ok(machine)
}

/// The place of the `pre` or `fby` in `node` that starts at byte `start`.
fn delayed_at(node: &ast::Node, start: usize) -> Option<Span> {
    let mut found = None;
    let mut visit = |expr: &ast::Expr| {
        let delayed = matches!(
            expr.kind,
            ExprKind::Unary {
                op: UnaryOp::Pre,
                ..
            } | ExprKind::Binary {
                op: BinaryOp::Fby,
                ..
            }
        );
        if delayed && expr.span.start == start {
            found = Some(expr.span);
        }
    };
    for item in &node.body {
        match item {
            ast::Item::Equation(equation) => equation.rhs.walk(&mut visit),
            ast::Item::Assert(assert) => assert.expr.walk(&mut visit),
            ast::Item::Property(property) => property.expr.walk(&mut visit),
        }
    }
    for bound in node.bounds() {
        bound.walk(&mut visit);
    }
    found
}

/// A piece of source on one line, cut if it is long.
pub(crate) fn shorten(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > 40 {
        format!("{}…", text.chars().take(39).collect::<String>())
    } else {
        text
    }
}

/// The Lustre type of a solver sort.
fn sort_name(sort: &crate::smt::Sort) -> String {
    use crate::smt::Sort;
    match sort {
        Sort::Bool => "bool".to_owned(),
        Sort::Int => "int".to_owned(),
        Sort::Real => "real".to_owned(),
        Sort::Uninterpreted(name) | Sort::Enum(name) => name.clone(),
        Sort::BitVec(machine) => machine.to_string(),
        Sort::Array(element) => format!("{}^_", sort_name(element)),
        Sort::Record(name) => name.clone(),
    }
}

/// The name of every instance, by its path, in order: empty for the root,
/// `counter#1` for a call, `outer#1.inner#1` for a call inside a call. The
/// calls of one node are counted in the order of the paths.
pub(crate) fn instance_names<'p>(paths: impl Iterator<Item = &'p str>) -> Vec<String> {
    let mut by_path: HashMap<&str, String> = HashMap::new();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let mut names = Vec::new();
    for path in paths {
        let name = match path.rsplit_once('/') {
            None => String::new(),
            Some((parent, call)) => {
                let callee = call.rsplit_once('@').map_or(call, |(callee, _)| callee);
                let count = counts.entry(callee).or_default();
                *count += 1;
                match by_path.get(parent).map(String::as_str) {
                    None | Some("") => format!("{callee}#{count}"),
                    Some(parent) => format!("{parent}.{callee}#{count}"),
                }
            }
        };
        by_path.insert(path, name.clone());
        names.push(name);
    }
    names
}

/// `term` with Lustre operators, its solver names written as `names` says.
pub(crate) fn lustre_text(term: &Term, names: &HashMap<String, String>) -> String {
    let names = Names {
        variables: HashMap::new(),
        solver: names.clone(),
    };
    names.render(&lustre_operators(term), 0, 0)
}

/// `term` with the bit vector operators of SMT-LIB written as Lustre's, and
/// what numbers alone decide worked out: an indexed definition spelled out
/// element by element reads `w'[1] = w[0]`, not
/// `if 1 = 0 then x' else w[1 - 1]`.
fn lustre_operators(term: &Term) -> Term {
    match term {
        Term::App(op, args) => fold(Term::App(
            lustre_operator(op).unwrap_or(op),
            args.iter().map(lustre_operators).collect(),
        )),
        Term::Indexed(op, indices, args) => Term::Indexed(
            op,
            indices.clone(),
            args.iter().map(lustre_operators).collect(),
        ),
        Term::Converted { to, from, term } => Term::Converted {
            to: *to,
            from: Box::new(lustre_operators(from)),
            term: term.clone(),
        },
        other => other.clone(),
    }
}

/// An operator applied to numbers or truth values, worked out.
fn fold(term: Term) -> Term {
    let Term::App(op, args) = term else {
        return term;
    };
    match (op, args.as_slice()) {
        ("ite", [Term::Bool(condition), then, otherwise]) => {
            if *condition {
                then.clone()
            } else {
                otherwise.clone()
            }
        }
        ("not", [Term::Bool(value)]) => Term::Bool(!value),
        ("=", [Term::Int(a), Term::Int(b)]) => Term::Bool(a == b),
        ("+", [Term::Int(a), Term::Int(b)]) => Term::Int(a + b),
        ("-", [Term::Int(a), Term::Int(b)]) => Term::Int(a - b),
        _ => Term::App(op, args),
    }
}

/// The Lustre operator that a bit vector operator of SMT-LIB stands for.
fn lustre_operator(op: &str) -> Option<&'static str> {
    Some(match op {
        "bvadd" => "+",
        "bvsub" | "bvneg" => "-",
        "bvmul" => "*",
        "bvsdiv" | "bvudiv" => "div",
        "bvsrem" | "bvurem" => "mod",
        "bvslt" | "bvult" => "<",
        "bvsle" | "bvule" => "<=",
        "bvsgt" | "bvugt" => ">",
        "bvsge" | "bvuge" => ">=",
        "bvshl" => "lsh",
        "bvashr" | "bvlshr" => "rsh",
        "bvnot" => "!",
        "bvand" => "&&",
        "bvor" => "||",
        "bv2nat" => "int",
        _ => return None,
    })
}

/// How solver names are written.
#[derive(Default)]
struct Names {
    /// Variables of instances, by `path.name`, without the position.
    variables: HashMap<String, String>,
    /// Other solver names, written the same at every position.
    solver: HashMap<String, String>,
}

impl Names {
    fn add(&mut self, stem: String, display: String) {
        self.variables.insert(stem, display);
    }

    /// `x@k` is `x` at position `now - 1` or before the transition, `x'` at
    /// position `now` after it. At position 0 there is no before.
    fn name(&self, solver_name: &str, now: usize) -> String {
        if let Some(display) = self.solver.get(solver_name) {
            return display.clone();
        }
        let Some((stem, position)) = solver_name.rsplit_once('@') else {
            return solver_name.to_owned();
        };
        match (self.variables.get(stem), position.parse::<usize>()) {
            (Some(display), Ok(position)) if now > 0 && position == now => format!("{display}'"),
            (Some(display), Ok(_)) => display.clone(),
            _ => solver_name.to_owned(),
        }
    }

    /// A constraint: an equation keeps its left side bare.
    fn constraint(&self, term: &Term, now: usize) -> String {
        let term = &lustre_operators(term);
        match term {
            Term::App("=", args)
                if args.len() == 2 && matches!(args[0], Term::Var(_) | Term::App("select", _)) =>
            {
                format!(
                    "{} = {}",
                    self.render(&args[0], now, 0),
                    self.render(&args[1], now, 0)
                )
            }
            _ => self.render(term, now, 0),
        }
    }

    /// `term` with Lustre operators, in parentheses if it binds less tightly
    /// than `needed`. The levels follow Kind 2: unary minus binds less
    /// tightly than `*`, so `-(a * b)` is written `-a * b`.
    fn render(&self, term: &Term, now: usize, needed: u8) -> String {
        let (text, level) = self.write(term, now);
        if level < needed {
            format!("({text})")
        } else {
            text
        }
    }

    fn write(&self, term: &Term, now: usize) -> (String, u8) {
        const ATOM: u8 = 12;
        let render = |term: &Term, needed: u8| self.render(term, now, needed);
        match term {
            Term::Bits(machine, value) if value.sign() == num_bigint::Sign::Minus => {
                (format!("({machine} ({value}))"), ATOM)
            }
            Term::Bits(machine, value) => (format!("({machine} {value})"), ATOM),
            Term::Converted { to, from, .. } => (format!("({to} {})", render(from, 0)), ATOM),
            // `field.p.x r` is `r.x`; `record.p a b` is `p { x = a; y = b }`,
            // without the field names, which the term does not carry.
            Term::Call(name, args) => match (name.strip_prefix("field."), args.as_slice()) {
                (Some(field), [record]) => {
                    let field = field.rsplit_once('.').map_or(field, |(_, field)| field);
                    (format!("{}.{field}", render(record, ATOM)), ATOM)
                }
                _ => {
                    let name = name.strip_prefix("record.").unwrap_or(name);
                    let args: Vec<String> = args.iter().map(|arg| render(arg, 0)).collect();
                    (format!("{name} {{{}}}", args.join("; ")), ATOM)
                }
            },
            Term::Forall(bound, body) => {
                let names: Vec<String> =
                    bound.iter().map(|(name, _)| self.name(name, now)).collect();
                (
                    format!("for all {}: {}", names.join(", "), render(body, 0)),
                    0,
                )
            }
            Term::ConstArray(_, value) => (format!("{}^_", render(value, ATOM)), ATOM),
            // A conversion from `int`, given its sign by `sign_bits`.
            Term::Indexed(sign @ ("int" | "uint"), indices, args)
                if indices.len() == 1 && args.len() == 1 =>
            {
                (
                    format!("({sign}{} {})", indices[0], render(&args[0], 0)),
                    ATOM,
                )
            }
            Term::Indexed(op, indices, args) => {
                let indices: Vec<String> = indices.iter().map(ToString::to_string).collect();
                let args: Vec<String> = args.iter().map(|arg| render(arg, 0)).collect();
                (
                    format!("{op}[{}]({})", indices.join(", "), args.join(", ")),
                    ATOM,
                )
            }
            Term::Bool(value) => (value.to_string(), ATOM),
            Term::Int(value) if value.sign() == num_bigint::Sign::Minus => {
                (format!("-{}", -value), 7)
            }
            Term::Int(value) => (value.to_string(), ATOM),
            Term::Real(value) => {
                let text = Value::Real(value.clone()).to_string();
                let level = if text.starts_with('-') { 7 } else { ATOM };
                (text, level)
            }
            Term::Var(name) => (self.name(name, now), ATOM),
            Term::App(op, args) => match (*op, args.as_slice()) {
                ("select", [array, at]) => {
                    (format!("{}[{}]", render(array, ATOM), render(at, 0)), ATOM)
                }
                ("store", [array, at, value]) => (
                    format!(
                        "({} with [{}] = {})",
                        render(array, 0),
                        render(at, 0),
                        render(value, 0)
                    ),
                    ATOM,
                ),
                // Solvers write `x > 3` as `not (x <= 3)`.
                ("not", [Term::App(comparison @ ("<" | "<=" | ">" | ">="), pair)])
                    if pair.len() == 2 =>
                {
                    let flipped = match *comparison {
                        "<" => ">=",
                        "<=" => ">",
                        ">" => "<=",
                        _ => "<",
                    };
                    (
                        format!("{} {flipped} {}", render(&pair[0], 6), render(&pair[1], 6)),
                        5,
                    )
                }
                ("not", [Term::App("=", pair)]) if pair.len() == 2 => (
                    format!("{} <> {}", render(&pair[0], 6), render(&pair[1], 6)),
                    5,
                ),
                ("not", [operand]) => (format!("not {}", render(operand, 11)), 11),
                ("!", [operand]) => (format!("!{}", render(operand, 11)), 11),
                ("to_real", [operand]) => (format!("real {}", render(operand, 11)), 11),
                ("to_int" | "int", [operand]) => (format!("int {}", render(operand, 11)), 11),
                ("-", [operand]) => (format!("-{}", render(operand, 8)), 7),
                ("ite", [condition, then, otherwise]) => (
                    format!(
                        "if {} then {} else {}",
                        render(condition, 1),
                        render(then, 1),
                        render(otherwise, 1)
                    ),
                    1,
                ),
                ("and" | "or", operands) => {
                    let level = if *op == "and" { 4 } else { 3 };
                    let parts: Vec<String> = operands
                        .iter()
                        .map(|operand| render(operand, level))
                        .collect();
                    (parts.join(&format!(" {op} ")), level)
                }
                (_, [left, right]) => {
                    let (level, left_needed, right_needed) = match *op {
                        // Kind 2's shifts bind tighter than `*`, and do not chain.
                        "lsh" | "rsh" => (10, 11, 11),
                        "*" | "/" | "div" | "mod" => (8, 8, 9),
                        "+" | "-" => (6, 6, 7),
                        "=" | "<" | "<=" | ">" | ">=" => (5, 6, 6),
                        "xor" => (3, 3, 4),
                        "=>" => (2, 3, 2),
                        _ => (0, ATOM, ATOM),
                    };
                    (
                        format!(
                            "{} {op} {}",
                            render(left, left_needed),
                            render(right, right_needed)
                        ),
                        level,
                    )
                }
                _ => (term.to_string(), ATOM),
            },
        }
    }
}
