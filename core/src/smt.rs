//! The SMT layer: terms, their SMT-LIB text, and the session through which
//! the engines reach a solver.
//!
//! This crate contains no solver. A backend implements [`SolverSession`], and
//! its only job is to pass one command to a solver and return the reply. The
//! CLI does that with a subprocess; the web app will do it with a solver in
//! the browser. Because that solver cannot be called synchronously, the trait
//! and everything built on it are async.

use std::fmt;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::Signed;

use crate::types::MachineType;
use crate::value::{Value, wrap};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sort {
    Bool,
    Int,
    Real,
    /// An abstract Lustre type: a sort that the solver knows nothing about.
    Uninterpreted(String),
    /// An enumeration: a datatype with one constructor per value.
    Enum(String),
    /// A machine integer: a bit vector. The solver does not know the sign;
    /// the operators and the reading of values do.
    BitVec(MachineType),
    /// An array, indexed by `Int`. Only the indices below its size have a
    /// meaning; the others can hold anything.
    Array(Box<Sort>),
    /// A record: a datatype with one constructor, `record.p`, and an accessor
    /// per field, `field.p.x`.
    Record(String),
}

/// The solver's name for the constructor of the record type `record`.
pub(crate) fn record_symbol(record: &str) -> String {
    format!("record.{record}")
}

/// The solver's name for the accessor of `field` in the record type `record`.
pub(crate) fn field_symbol(record: &str, field: &str) -> String {
    format!("field.{record}.{field}")
}

/// The solver's name for a value of an enumeration. The prefix keeps it apart
/// from the solver's own symbols, and tells it apart in a model.
pub(crate) fn variant_symbol(name: &str) -> String {
    format!("enum.{name}")
}

impl fmt::Display for Sort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Sort::Bool => f.write_str("Bool"),
            Sort::Int => f.write_str("Int"),
            Sort::Real => f.write_str("Real"),
            Sort::Uninterpreted(name) | Sort::Enum(name) | Sort::Record(name) => {
                write!(f, "|{name}|")
            }
            Sort::BitVec(machine) => write!(f, "(_ BitVec {})", machine.bits),
            Sort::Array(element) => write!(f, "(Array Int {element})"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Term {
    Bool(bool),
    Int(BigInt),
    Real(BigRational),
    /// A declared constant. The name is quoted when printed, so it may
    /// contain any character except `|` and `\`.
    Var(String),
    /// An operator of SMT-LIB applied to arguments.
    App(&'static str, Vec<Term>),
    /// A machine integer, by its value in range.
    Bits(MachineType, BigInt),
    /// An indexed operator of SMT-LIB applied to arguments:
    /// `((_ extract 7 0) x)`.
    Indexed(&'static str, Vec<u32>, Vec<Term>),
    /// A function the program declares to the solver, applied: a record's
    /// constructor or accessor. The name is quoted when printed.
    Call(String, Vec<Term>),
    /// `(forall ((|i| Int)) body)`.
    Forall(Vec<(String, Sort)>, Box<Term>),
    /// An array with `value` at every index: `((as const (Array Int Int)) 0)`.
    ConstArray(Sort, Box<Term>),
    /// A conversion to a machine integer: written to the solver as `term`
    /// (an `int2bv`, an `extract` or an extension of `from`), and to people
    /// as `uint8 from`.
    Converted {
        to: MachineType,
        from: Box<Term>,
        term: Box<Term>,
    },
}

impl Term {
    pub fn var(name: impl Into<String>) -> Term {
        Term::Var(name.into())
    }

    pub fn negated(self) -> Term {
        Term::App("not", vec![self])
    }

    /// Whether a `forall` is inside.
    pub fn has_quantifier(&self) -> bool {
        match self {
            Term::Forall(..) => true,
            Term::App(_, args) | Term::Indexed(_, _, args) | Term::Call(_, args) => {
                args.iter().any(Term::has_quantifier)
            }
            Term::ConstArray(_, value) => value.has_quantifier(),
            Term::Converted { term, .. } => term.has_quantifier(),
            Term::Bool(_) | Term::Int(_) | Term::Real(_) | Term::Var(_) | Term::Bits(..) => false,
        }
    }

    pub fn eq(self, other: Term) -> Term {
        Term::App("=", vec![self, other])
    }

    /// The term that stands for `value`, if it is a single value.
    pub fn of_value(value: &Value) -> Option<Term> {
        Some(match value {
            Value::Bool(value) => Term::Bool(*value),
            Value::Int(value) => Term::Int(value.clone()),
            Value::Real(value) => Term::Real(value.clone()),
            Value::Enum(name) => Term::var(variant_symbol(name)),
            Value::Machine(machine, value) => Term::Bits(*machine, value.clone()),
            Value::Array(_) | Value::Record(_) => return None,
            Value::Tuple(_) | Value::Nil => return None,
        })
    }

    /// The disjunction of `terms`; `false` if there are none.
    pub fn or(mut terms: Vec<Term>) -> Term {
        match terms.len() {
            0 => Term::Bool(false),
            1 => terms.remove(0),
            _ => Term::App("or", terms),
        }
    }

    /// The conjunction of `terms`; `true` if there are none.
    pub fn and(mut terms: Vec<Term>) -> Term {
        match terms.len() {
            0 => Term::Bool(true),
            1 => terms.remove(0),
            _ => Term::App("and", terms),
        }
    }
}

impl fmt::Display for Term {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Term::Bool(value) => write!(f, "{value}"),
            Term::Int(value) if value.is_negative() => write!(f, "(- {})", value.abs()),
            Term::Int(value) => write!(f, "{value}"),
            Term::Real(value) => {
                let (numer, denom) = (value.numer().abs(), value.denom());
                let magnitude = format!("(/ {numer}.0 {denom}.0)");
                if value.is_negative() {
                    write!(f, "(- {magnitude})")
                } else {
                    f.write_str(&magnitude)
                }
            }
            Term::Var(name) => write!(f, "|{name}|"),
            Term::App(op, args) => {
                write!(f, "({op}")?;
                for arg in args {
                    write!(f, " {arg}")?;
                }
                f.write_str(")")
            }
            Term::Bits(machine, value) => {
                let unsigned = MachineType {
                    signed: false,
                    bits: machine.bits,
                };
                write!(f, "(_ bv{} {})", wrap(unsigned, value), machine.bits)
            }
            Term::Converted { term, .. } => write!(f, "{term}"),
            Term::Call(name, args) if args.is_empty() => write!(f, "|{name}|"),
            Term::Call(name, args) => {
                write!(f, "(|{name}|")?;
                for arg in args {
                    write!(f, " {arg}")?;
                }
                f.write_str(")")
            }
            Term::Forall(bound, body) => {
                f.write_str("(forall (")?;
                for (index, (name, sort)) in bound.iter().enumerate() {
                    if index > 0 {
                        f.write_str(" ")?;
                    }
                    write!(f, "(|{name}| {sort})")?;
                }
                write!(f, ") {body})")
            }
            Term::ConstArray(sort, value) => write!(f, "((as const {sort}) {value})"),
            Term::Indexed(op, indices, args) => {
                write!(f, "((_ {op}")?;
                for index in indices {
                    write!(f, " {index}")?;
                }
                f.write_str(")")?;
                for arg in args {
                    write!(f, " {arg}")?;
                }
                f.write_str(")")
            }
        }
    }
}

/// Why a solver could not be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SolverError(pub String);

impl fmt::Display for SolverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SolverError {}

/// A conversation with an SMT solver, one command at a time.
///
/// The session is incremental: declarations, assertions, `push` and `pop`
/// persist between calls. The solver must run with `:print-success true`, so
/// that every command has exactly one reply; [`Solver::start`] sets it.
#[allow(async_fn_in_trait)]
pub trait SolverSession {
    /// Sends one SMT-LIB command and returns the solver's reply to it.
    async fn exchange(&mut self, command: &str) -> Result<String, SolverError>;

    /// Says what the next check asks. A solver has no use for it; a session
    /// that keeps a transcript writes it next to the commands.
    fn note(&mut self, _text: &str) {}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Satisfiability {
    Sat,
    Unsat,
    Unknown,
}

/// The typed commands that the engines use, on top of a session.
pub struct Solver<S: SolverSession> {
    session: S,
}

impl<S: SolverSession> Solver<S> {
    pub async fn start(mut session: S) -> Result<Self, SolverError> {
        // The first command must make the solver acknowledge all the others.
        let reply = session.exchange("(set-option :print-success true)").await?;
        expect_success("(set-option :print-success true)", &reply)?;
        let mut solver = Self { session };
        solver.command("(set-option :produce-models true)").await?;
        Ok(solver)
    }

    /// A session for constrained Horn clauses (`HORN` logic), whose checks
    /// give up after `timeout` milliseconds.
    pub async fn start_horn(mut session: S, timeout: u64) -> Result<Self, SolverError> {
        let reply = session.exchange("(set-option :print-success true)").await?;
        expect_success("(set-option :print-success true)", &reply)?;
        let mut solver = Self { session };
        solver
            .command(&format!("(set-option :timeout {timeout})"))
            .await?;
        solver.command("(set-logic HORN)").await?;
        Ok(solver)
    }

    /// A command that the typed methods do not cover, which must succeed.
    pub async fn raw(&mut self, command: &str) -> Result<(), SolverError> {
        self.command(command).await
    }

    pub fn note(&mut self, text: &str) {
        self.session.note(text);
    }

    async fn command(&mut self, command: &str) -> Result<(), SolverError> {
        let reply = self.session.exchange(command).await?;
        expect_success(command, &reply)
    }

    pub async fn declare_sort(&mut self, name: &str) -> Result<(), SolverError> {
        self.command(&format!("(declare-sort |{name}| 0)")).await
    }

    pub async fn declare_enum(
        &mut self,
        name: &str,
        variants: &[String],
    ) -> Result<(), SolverError> {
        let constructors: Vec<String> = variants
            .iter()
            .map(|variant| format!("(|{}|)", variant_symbol(variant)))
            .collect();
        self.command(&format!(
            "(declare-datatypes ((|{name}| 0)) (({})))",
            constructors.join(" ")
        ))
        .await
    }

    pub async fn declare_record(
        &mut self,
        name: &str,
        fields: &[(String, Sort)],
    ) -> Result<(), SolverError> {
        let fields: Vec<String> = fields
            .iter()
            .map(|(field, sort)| format!("(|{}| {sort})", field_symbol(name, field)))
            .collect();
        self.command(&format!(
            "(declare-datatypes ((|{name}| 0)) (((|{}| {}))))",
            record_symbol(name),
            fields.join(" ")
        ))
        .await
    }

    /// An uninterpreted function: the same arguments give the same value.
    pub async fn declare_function(
        &mut self,
        name: &str,
        arguments: &[Sort],
        result: &Sort,
    ) -> Result<(), SolverError> {
        let arguments: Vec<String> = arguments.iter().map(Sort::to_string).collect();
        self.command(&format!(
            "(declare-fun |{name}| ({}) {result})",
            arguments.join(" ")
        ))
        .await
    }

    pub async fn declare(&mut self, name: &str, sort: &Sort) -> Result<(), SolverError> {
        self.command(&format!("(declare-const |{name}| {sort})"))
            .await
    }

    pub async fn assert(&mut self, term: &Term) -> Result<(), SolverError> {
        self.command(&format!("(assert {term})")).await
    }

    pub async fn push(&mut self) -> Result<(), SolverError> {
        self.command("(push 1)").await
    }

    pub async fn pop(&mut self) -> Result<(), SolverError> {
        self.command("(pop 1)").await
    }

    pub async fn check(&mut self) -> Result<Satisfiability, SolverError> {
        let reply = self.session.exchange("(check-sat)").await?;
        match reply.trim() {
            "sat" => Ok(Satisfiability::Sat),
            "unsat" => Ok(Satisfiability::Unsat),
            "unknown" => Ok(Satisfiability::Unknown),
            other => Err(SolverError(format!(
                "unexpected reply to (check-sat): {other}"
            ))),
        }
    }

    /// The values that the last satisfiable check gives to `terms`.
    pub async fn evaluate(&mut self, terms: &[Term]) -> Result<Vec<Value>, SolverError> {
        if terms.is_empty() {
            return Ok(Vec::new());
        }
        let list: Vec<String> = terms.iter().map(ToString::to_string).collect();
        self.get_values(&list).await
    }

    /// What remains of `body` once the solver eliminates the constants in
    /// `bound`, simplified: a condition on the other constants. `None` if the
    /// reply is not a formula this module reads.
    pub async fn eliminate(
        &mut self,
        bound: &[(String, Sort)],
        body: &Term,
    ) -> Result<Option<Term>, SolverError> {
        let formula = if bound.is_empty() {
            body.to_string()
        } else {
            let bindings: Vec<String> = bound
                .iter()
                .map(|(name, sort)| format!("(|{name}| {sort})"))
                .collect();
            format!("(exists ({}) {body})", bindings.join(" "))
        };
        self.push().await?;
        self.command(&format!("(assert {formula})")).await?;
        let reply = self
            .session
            .exchange("(apply (then qe ctx-solver-simplify))")
            .await;
        self.pop().await?;
        let reply = reply?;
        Ok(goal_of(&reply))
    }

    /// The values that the last satisfiable check gave to `names`. A value
    /// that is not a boolean, a number or an enumeration value comes back as
    /// `Nil`.
    pub async fn values(&mut self, names: &[String]) -> Result<Vec<Value>, SolverError> {
        if names.is_empty() {
            return Ok(Vec::new());
        }
        let list: Vec<String> = names.iter().map(|name| format!("|{name}|")).collect();
        self.get_values(&list).await
    }

    async fn get_values(&mut self, list: &[String]) -> Result<Vec<Value>, SolverError> {
        let command = format!("(get-value ({}))", list.join(" "));
        let reply = self.session.exchange(&command).await?;
        let malformed = || SolverError(format!("unexpected reply to (get-value ...): {reply}"));
        let Some(Sexp::List(pairs)) = Sexp::parse(&reply) else {
            return Err(malformed());
        };
        if pairs.len() != list.len() {
            return Err(malformed());
        }
        pairs
            .iter()
            .map(|pair| match pair {
                Sexp::List(pair) if pair.len() == 2 => Ok(value_of(&pair[1])),
                _ => Err(malformed()),
            })
            .collect()
    }
}

fn expect_success(command: &str, reply: &str) -> Result<(), SolverError> {
    if reply.trim() == "success" {
        Ok(())
    } else {
        Err(SolverError(format!(
            "the solver rejected `{command}`: {}",
            reply.trim()
        )))
    }
}

/// A parsed reply: an atom or a list.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Sexp {
    Atom(String),
    List(Vec<Sexp>),
}

impl Sexp {
    fn parse(text: &str) -> Option<Sexp> {
        let mut chars = text.chars().peekable();
        let sexp = Self::read(&mut chars)?;
        Some(sexp)
    }

    fn read(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<Sexp> {
        while chars.peek().is_some_and(|c| c.is_whitespace()) {
            chars.next();
        }
        match chars.next()? {
            '(' => {
                let mut items = Vec::new();
                loop {
                    while chars.peek().is_some_and(|c| c.is_whitespace()) {
                        chars.next();
                    }
                    if chars.peek() == Some(&')') {
                        chars.next();
                        return Some(Sexp::List(items));
                    }
                    items.push(Self::read(chars)?);
                }
            }
            '|' => {
                let mut atom = String::new();
                for c in chars.by_ref() {
                    if c == '|' {
                        break;
                    }
                    atom.push(c);
                }
                Some(Sexp::Atom(atom))
            }
            first => {
                let mut atom = String::from(first);
                while let Some(c) = chars.peek() {
                    if c.is_whitespace() || *c == '(' || *c == ')' {
                        break;
                    }
                    atom.push(*c);
                    chars.next();
                }
                Some(Sexp::Atom(atom))
            }
        }
    }
}

/// Reads a model value: `true`, `5`, `(- 5)`, `1.5`, `(/ 1.0 3.0)`,
/// `(- (/ 1.0 3.0))`, `|enum.red|`, or a bit vector `#x7f`, `#b0101`,
/// `(_ bv5 8)`. A bit vector is read as unsigned; [`Value::as_type`] gives it
/// its sign.
fn value_of(sexp: &Sexp) -> Value {
    if let Some(bits) = bits_of(sexp) {
        return bits;
    }
    match sexp {
        Sexp::Atom(atom) => match atom.as_str() {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            text if text.starts_with("enum.") => Value::Enum(text["enum.".len()..].to_owned()),
            text if text.contains('.') => {
                crate::value::parse_real(text).map_or(Value::Nil, Value::Real)
            }
            text => text.parse().map_or(Value::Nil, Value::Int),
        },
        Sexp::List(items) => match items.as_slice() {
            [Sexp::Atom(op), operand] if op == "-" => match value_of(operand) {
                Value::Int(value) => Value::Int(-value),
                Value::Real(value) => Value::Real(-value),
                _ => Value::Nil,
            },
            [Sexp::Atom(op), numer, denom] if op == "/" => {
                match (as_rational(&value_of(numer)), as_rational(&value_of(denom))) {
                    (Some(numer), Some(denom)) if !num_traits::Zero::is_zero(&denom) => {
                        Value::Real(numer / denom)
                    }
                    _ => Value::Nil,
                }
            }
            _ => Value::Nil,
        },
    }
}

/// The formula of the one goal in a reply to `(apply ...)`:
/// `(goals (goal f1 f2 :precision precise :depth 2))`, as the conjunction of
/// its formulas.
fn goal_of(reply: &str) -> Option<Term> {
    let Sexp::List(goals) = Sexp::parse(reply)? else {
        return None;
    };
    let [Sexp::Atom(head), Sexp::List(goal)] = goals.as_slice() else {
        return None;
    };
    if head != "goals" || goal.first() != Some(&Sexp::Atom("goal".to_owned())) {
        return None;
    }
    let formulas: Vec<Term> = goal[1..]
        .iter()
        .take_while(|item| !matches!(item, Sexp::Atom(atom) if atom.starts_with(':')))
        .map(term_of)
        .collect::<Option<_>>()?;
    Some(Term::and(formulas))
}

/// The operators that [`term_of`] reads.
const OPERATORS: &[&str] = &[
    "and", "or", "not", "=>", "=", "<", "<=", ">", ">=", "+", "-", "*", "/", "div", "mod", "ite",
    "xor", "to_real", "to_int", "bvadd", "bvsub", "bvmul", "bvneg", "bvnot", "bvsdiv", "bvudiv",
    "bvsrem", "bvurem", "bvshl", "bvashr", "bvlshr", "bvslt", "bvsle", "bvsgt", "bvsge", "bvult",
    "bvule", "bvugt", "bvuge", "bv2nat", "bvand", "bvor",
];

/// A formula in a solver's reply as a term; `None` for anything else, such
/// as a quantifier that was not eliminated.
fn term_of(sexp: &Sexp) -> Option<Term> {
    if let Some(Value::Machine(machine, value)) = bits_of(sexp) {
        return Some(Term::Bits(machine, value));
    }
    match sexp {
        Sexp::Atom(atom) => Some(match atom.as_str() {
            "true" => Term::Bool(true),
            "false" => Term::Bool(false),
            text if text.starts_with(|c: char| c.is_ascii_digit()) => match value_of(sexp) {
                Value::Int(value) => Term::Int(value),
                Value::Real(value) => Term::Real(value),
                _ => return None,
            },
            name => Term::var(name),
        }),
        Sexp::List(items) => {
            // An indexed operator: `((_ int_to_bv 8) b)`.
            if let Some((Sexp::List(head), args)) = items.split_first()
                && let [Sexp::Atom(underscore), Sexp::Atom(name), indices @ ..] = head.as_slice()
                && underscore == "_"
            {
                let op = match name.as_str() {
                    "int2bv" | "int_to_bv" => "int2bv",
                    "extract" => "extract",
                    "zero_extend" => "zero_extend",
                    "sign_extend" => "sign_extend",
                    _ => return None,
                };
                let indices: Vec<u32> = indices
                    .iter()
                    .map(|index| match index {
                        Sexp::Atom(index) => index.parse().ok(),
                        Sexp::List(_) => None,
                    })
                    .collect::<Option<_>>()?;
                let args: Vec<Term> = args.iter().map(term_of).collect::<Option<_>>()?;
                return Some(Term::Indexed(op, indices, args));
            }
            let (Sexp::Atom(op), args) = items.split_first()? else {
                return None;
            };
            let args: Vec<Term> = args.iter().map(term_of).collect::<Option<_>>()?;
            if op == "distinct" && args.len() == 2 {
                let [a, b]: [Term; 2] = args.try_into().ok()?;
                return Some(a.eq(b).negated());
            }
            let op = OPERATORS.iter().find(|known| **known == op)?;
            Some(Term::App(op, args))
        }
    }
}

/// A bit vector constant, as an unsigned machine integer of its width.
fn bits_of(sexp: &Sexp) -> Option<Value> {
    let (value, bits) = match sexp {
        Sexp::Atom(atom) => {
            if let Some(hex) = atom.strip_prefix("#x") {
                (BigInt::parse_bytes(hex.as_bytes(), 16)?, 4 * hex.len())
            } else {
                let binary = atom.strip_prefix("#b")?;
                (BigInt::parse_bytes(binary.as_bytes(), 2)?, binary.len())
            }
        }
        Sexp::List(items) => match items.as_slice() {
            [Sexp::Atom(underscore), Sexp::Atom(value), Sexp::Atom(width)]
                if underscore == "_" && value.starts_with("bv") =>
            {
                (value[2..].parse().ok()?, width.parse().ok()?)
            }
            _ => return None,
        },
    };
    let machine = MachineType {
        signed: false,
        bits: u32::try_from(bits).ok()?,
    };
    Some(Value::Machine(machine, value))
}

fn as_rational(value: &Value) -> Option<BigRational> {
    match value {
        Value::Int(value) => Some(BigRational::from_integer(value.clone())),
        Value::Real(value) => Some(value.clone()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terms_print_as_smt_lib() {
        let term = Term::App(
            "=>",
            vec![
                Term::var("top.x@0").eq(Term::Int(BigInt::from(-3))),
                Term::App(
                    "<",
                    vec![
                        Term::Real(BigRational::new((-1).into(), 3.into())),
                        Term::var("r"),
                    ],
                ),
            ],
        );
        assert_eq!(
            term.to_string(),
            "(=> (= |top.x@0| (- 3)) (< (- (/ 1.0 3.0)) |r|))"
        );
    }

    #[test]
    fn model_values_are_read_in_every_form_z3_prints() {
        let reply = "((|a| true) (|b| (- 5))\n (|c| (/ 1.0 3.0)) (|d| (- (/ 7.0 2.0))) (|e| 2.0) (|f| T!val!0)\n (|g| |enum.red|))";
        let Some(Sexp::List(pairs)) = Sexp::parse(reply) else {
            panic!("not a list");
        };
        let values: Vec<String> = pairs
            .iter()
            .map(|pair| match pair {
                Sexp::List(pair) => value_of(&pair[1]).to_string(),
                Sexp::Atom(_) => panic!("not a pair"),
            })
            .collect();
        assert_eq!(values, ["true", "-5", "1/3", "-3.5", "2.0", "_", "red"]);
    }
}
