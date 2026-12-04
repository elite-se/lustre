//! The interpreter: runs a node step by step, without a solver.
//!
//! Lustre is a dataflow language, so every expression is computed in every
//! step, whether its value is used or not. That is what keeps the memory of
//! `pre` and of called nodes right: a node inside an `if` branch that was not
//! taken still advances.
//!
//! A step has two phases. The first computes every variable; `pre e` reads
//! what was stored in the previous step. The second evaluates the operand of
//! every `pre` and stores it for the next step. The split is necessary:
//! `x = pre y; y = x + 1;` is a valid program, and computing the operand `y`
//! while computing `x` would chase its own tail.

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use lustre_parser::ast::{self, BinaryOp, ExprKind, UnaryOp};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{Signed, Zero};

use crate::value::{Value, parse_real};
use crate::{Analysis, Span};

/// Why a simulation cannot go on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimError {
    pub message: String,
    /// Where in the source the problem arose, if it has a place.
    pub span: Option<Span>,
}

impl SimError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            span: None,
        }
    }

    fn at(message: impl Into<String>, span: Span) -> Self {
        Self {
            message: message.into(),
            span: Some(span),
        }
    }
}

impl fmt::Display for SimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for SimError {}

/// What one step produced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// One value per output of the node, in declaration order.
    pub outputs: Vec<Value>,
    /// One value per local variable of the node, in declaration order.
    pub locals: Vec<Value>,
    /// The value of each property of the node, in source order, with the place
    /// of the property.
    pub properties: Vec<(Span, Value)>,
    /// The assertions that were false in this step.
    pub failed_assertions: Vec<Span>,
}

/// A running simulation of one node.
pub struct Simulator<'a> {
    program: Program<'a>,
    root: Instance<'a>,
}

impl<'a> Simulator<'a> {
    /// Prepares to run `node`. `constants` gives a value to each constant that
    /// the program declares without one.
    pub fn new(
        analysis: &'a Analysis,
        node: &str,
        constants: &BTreeMap<String, Value>,
    ) -> Result<Self, SimError> {
        if analysis.has_errors() {
            return Err(SimError::new("the program has errors"));
        }
        let nodes: HashMap<&str, &ast::Node> = analysis
            .program
            .nodes()
            .map(|node| (node.name.name.as_str(), node))
            .collect();
        let root = *nodes
            .get(node)
            .ok_or_else(|| SimError::new(format!("the program has no node `{node}`")))?;

        let mut program = Program {
            nodes,
            global_constants: HashMap::new(),
        };
        for constant in analysis.program.constants() {
            let name = constant.name.name.as_str();
            let value = match (&constant.value, constants.get(name)) {
                (Some(expr), _) => Instance::detached().eval(&program, &Frame::default(), expr)?,
                (None, Some(value)) => value.clone(),
                (None, None) => {
                    return Err(SimError::at(
                        format!("constant `{name}` has no value; the simulation needs one"),
                        constant.name.span,
                    ));
                }
            };
            program.global_constants.insert(name, value);
        }
        Ok(Self {
            program,
            root: Instance::of(root),
        })
    }

    /// Runs one step. `inputs` holds one value per input, in declaration
    /// order.
    pub fn step(&mut self, inputs: &[Value]) -> Result<Step, SimError> {
        self.root.step(&self.program, inputs)
    }
}

/// The parts of the program that every node instance shares.
struct Program<'a> {
    nodes: HashMap<&'a str, &'a ast::Node>,
    global_constants: HashMap<&'a str, Value>,
}

/// One copy of a node, with its memory. Every call site has its own.
struct Instance<'a> {
    node: Option<&'a ast::Node>,
    steps_done: u64,
    /// For each `pre` and `fby`, by its place in the source: the value its
    /// operand had in the previous step.
    memory: HashMap<Span, Value>,
    /// The instance behind each call, by the place of the call.
    calls: HashMap<Span, Instance<'a>>,
    /// The values of the node's own constants. They never change.
    constants: Option<HashMap<&'a str, Value>>,
    /// The equation that defines each variable.
    equations: HashMap<&'a str, &'a ast::Equation>,
    /// The operand of every `pre` and the right-hand side of every `fby`, with
    /// the place of the operator: what phase 2 has to store.
    delayed: Vec<(Span, &'a ast::Expr)>,
}

/// What is known within one step of one instance.
#[derive(Default)]
struct Frame<'a> {
    inputs: HashMap<&'a str, Value>,
    constants: HashMap<&'a str, Value>,
    /// The variables computed so far.
    variables: std::cell::RefCell<HashMap<&'a str, Value>>,
    /// The result of each call made so far, so that a node runs once per step.
    call_results: std::cell::RefCell<HashMap<Span, Value>>,
}

impl<'a> Instance<'a> {
    fn of(node: &'a ast::Node) -> Self {
        let mut equations = HashMap::new();
        let mut delayed = Vec::new();
        for item in &node.body {
            let expr = match item {
                ast::Item::Equation(equation) => {
                    for target in &equation.lhs {
                        equations.insert(target.name.as_str(), equation);
                    }
                    &equation.rhs
                }
                ast::Item::Assert(assert) => &assert.expr,
                ast::Item::Property(property) => &property.expr,
            };
            expr.walk(&mut |expr| match &expr.kind {
                ExprKind::Unary {
                    op: UnaryOp::Pre,
                    operand,
                    ..
                } => delayed.push((expr.span, operand.as_ref())),
                ExprKind::Binary {
                    op: BinaryOp::Fby,
                    rhs,
                    ..
                } => delayed.push((expr.span, rhs.as_ref())),
                _ => {}
            });
        }
        Self {
            node: Some(node),
            steps_done: 0,
            memory: HashMap::new(),
            calls: HashMap::new(),
            constants: None,
            equations,
            delayed,
        }
    }

    /// An instance without a node, to evaluate global constants.
    fn detached() -> Self {
        Self {
            node: None,
            steps_done: 0,
            memory: HashMap::new(),
            calls: HashMap::new(),
            constants: None,
            equations: HashMap::new(),
            delayed: Vec::new(),
        }
    }

    fn step(&mut self, program: &Program<'a>, inputs: &[Value]) -> Result<Step, SimError> {
        let node = self.node.expect("only a node instance is stepped");
        if inputs.len() != node.inputs.len() {
            return Err(SimError::new(format!(
                "node `{}` has {} inputs, and {} values were given",
                node.name.name,
                node.inputs.len(),
                inputs.len()
            )));
        }

        let mut frame = Frame {
            inputs: node
                .inputs
                .iter()
                .map(|decl| decl.name.name.as_str())
                .zip(inputs.iter().cloned())
                .collect(),
            ..Frame::default()
        };
        if self.constants.is_none() {
            let mut constants = HashMap::new();
            for constant in &node.constants {
                frame.constants = constants.clone();
                let value = match &constant.value {
                    Some(expr) => self.eval(program, &frame, expr)?,
                    None => {
                        return Err(SimError::at(
                            format!("constant `{}` has no value", constant.name.name),
                            constant.name.span,
                        ));
                    }
                };
                constants.insert(constant.name.name.as_str(), value);
            }
            self.constants = Some(constants);
        }
        frame.constants = self.constants.clone().unwrap_or_default();

        // Phase 1: every equation, assertion and property.
        let mut properties = Vec::new();
        let mut failed_assertions = Vec::new();
        for item in &node.body {
            match item {
                ast::Item::Equation(equation) => self.define(program, &frame, equation)?,
                ast::Item::Assert(assert) => {
                    if self.eval(program, &frame, &assert.expr)? == Value::Bool(false) {
                        failed_assertions.push(assert.span);
                    }
                }
                ast::Item::Property(property) => {
                    properties.push((property.span, self.eval(program, &frame, &property.expr)?));
                }
            }
        }
        let outputs = node
            .outputs
            .iter()
            .map(|decl| self.variable(program, &frame, &decl.name.name, decl.name.span))
            .collect::<Result<_, _>>()?;
        let locals = node
            .locals
            .iter()
            .map(|decl| self.variable(program, &frame, &decl.name.name, decl.name.span))
            .collect::<Result<_, _>>()?;

        // Phase 2: what `pre` and `fby` will read in the next step.
        let mut next_memory = HashMap::with_capacity(self.delayed.len());
        for index in 0..self.delayed.len() {
            let (place, operand) = self.delayed[index];
            next_memory.insert(place, self.eval(program, &frame, operand)?);
        }
        self.memory = next_memory;
        self.steps_done += 1;

        Ok(Step {
            outputs,
            locals,
            properties,
            failed_assertions,
        })
    }

    /// Computes the variables that `equation` defines, unless they are known.
    fn define(
        &mut self,
        program: &Program<'a>,
        frame: &Frame<'a>,
        equation: &'a ast::Equation,
    ) -> Result<(), SimError> {
        let known = |name: &ast::Ident| frame.variables.borrow().contains_key(name.name.as_str());
        if equation.lhs.iter().all(known) {
            return Ok(());
        }
        let value = self.eval(program, frame, &equation.rhs)?;
        let mut variables = frame.variables.borrow_mut();
        match (equation.lhs.as_slice(), value) {
            ([only], value) => {
                variables.insert(only.name.as_str(), value);
            }
            (targets, Value::Tuple(values)) if targets.len() == values.len() => {
                for (target, value) in targets.iter().zip(values) {
                    variables.insert(target.name.as_str(), value);
                }
            }
            (targets, _) => {
                for target in targets {
                    variables.insert(target.name.as_str(), Value::Nil);
                }
            }
        }
        Ok(())
    }

    fn variable(
        &mut self,
        program: &Program<'a>,
        frame: &Frame<'a>,
        name: &str,
        span: Span,
    ) -> Result<Value, SimError> {
        if let Some(value) = frame.inputs.get(name).or_else(|| frame.constants.get(name)) {
            return Ok(value.clone());
        }
        if let Some(value) = frame.variables.borrow().get(name) {
            return Ok(value.clone());
        }
        let equation = self.equations.get(name).copied();
        if let Some(equation) = equation {
            self.define(program, frame, equation)?;
            if let Some(value) = frame.variables.borrow().get(name) {
                return Ok(value.clone());
            }
        }
        program
            .global_constants
            .get(name)
            .cloned()
            .ok_or_else(|| SimError::at(format!("`{name}` has no value"), span))
    }

    fn eval(
        &mut self,
        program: &Program<'a>,
        frame: &Frame<'a>,
        expr: &'a ast::Expr,
    ) -> Result<Value, SimError> {
        let first_step = self.steps_done == 0;
        Ok(match &expr.kind {
            ExprKind::Bool(value) => Value::Bool(*value),
            ExprKind::Int(text) => Value::Int(text.parse().map_err(|_| bad_literal(expr))?),
            ExprKind::Real(text) => Value::Real(parse_real(text).ok_or_else(|| bad_literal(expr))?),
            ExprKind::Error => Value::Nil,
            ExprKind::Name(name) => self.variable(program, frame, name, expr.span)?,
            ExprKind::Tuple(elements) => Value::Tuple(
                elements
                    .iter()
                    .map(|element| self.eval(program, frame, element))
                    .collect::<Result<_, _>>()?,
            ),
            ExprKind::Unary {
                op: UnaryOp::Pre, ..
            } => self.memory.get(&expr.span).cloned().unwrap_or(Value::Nil),
            ExprKind::Unary { op, operand, .. } => unary(*op, self.eval(program, frame, operand)?),
            ExprKind::Binary {
                op: BinaryOp::Fby,
                lhs,
                ..
            } => {
                let first = self.eval(program, frame, lhs)?;
                if first_step {
                    first
                } else {
                    self.memory.get(&expr.span).cloned().unwrap_or(Value::Nil)
                }
            }
            ExprKind::Binary {
                op: BinaryOp::Arrow,
                lhs,
                rhs,
                ..
            } => {
                // Both sides run in every step; only the choice differs.
                let first = self.eval(program, frame, lhs)?;
                let later = self.eval(program, frame, rhs)?;
                if first_step { first } else { later }
            }
            ExprKind::Binary {
                op,
                op_span,
                lhs,
                rhs,
            } => {
                let left = self.eval(program, frame, lhs)?;
                let right = self.eval(program, frame, rhs)?;
                binary(*op, left, right).map_err(|message| SimError::at(message, *op_span))?
            }
            ExprKind::If {
                condition,
                then_branch,
                else_branch,
            } => {
                let condition = self.eval(program, frame, condition)?;
                let then_value = self.eval(program, frame, then_branch)?;
                let else_value = self.eval(program, frame, else_branch)?;
                match condition {
                    Value::Bool(true) => then_value,
                    Value::Bool(false) => else_value,
                    _ => Value::Nil,
                }
            }
            ExprKind::Call { callee, args } => {
                if let Some(value) = frame.call_results.borrow().get(&expr.span) {
                    return Ok(value.clone());
                }
                let arguments: Vec<Value> = args
                    .iter()
                    .map(|arg| self.eval(program, frame, arg))
                    .collect::<Result<_, _>>()?;
                let node = *program.nodes.get(callee.name.as_str()).ok_or_else(|| {
                    SimError::at(format!("unknown node `{}`", callee.name), callee.span)
                })?;
                let instance = self
                    .calls
                    .entry(expr.span)
                    .or_insert_with(|| Instance::of(node));
                let mut outputs = instance.step(program, &arguments)?.outputs;
                let value = if outputs.len() == 1 {
                    outputs.remove(0)
                } else {
                    Value::Tuple(outputs)
                };
                frame
                    .call_results
                    .borrow_mut()
                    .insert(expr.span, value.clone());
                value
            }
        })
    }
}

fn bad_literal(expr: &ast::Expr) -> SimError {
    SimError::at("this literal is not a number", expr.span)
}

fn unary(op: UnaryOp, value: Value) -> Value {
    match (op, value) {
        (UnaryOp::Not, Value::Bool(value)) => Value::Bool(!value),
        (UnaryOp::Neg, Value::Int(value)) => Value::Int(-value),
        (UnaryOp::Neg, Value::Real(value)) => Value::Real(-value),
        // As in Kind 2 and SMT-LIB, `int` rounds towards minus infinity.
        (UnaryOp::ToInt, Value::Real(value)) => Value::Int(value.floor().to_integer()),
        (UnaryOp::ToInt, value @ Value::Int(_)) => value,
        (UnaryOp::ToReal, Value::Int(value)) => Value::Real(BigRational::from_integer(value)),
        (UnaryOp::ToReal, value @ Value::Real(_)) => value,
        _ => Value::Nil,
    }
}

fn binary(op: BinaryOp, left: Value, right: Value) -> Result<Value, String> {
    use BinaryOp::*;
    use Value::{Bool, Int, Real};
    Ok(match (op, left, right) {
        (Eq, Value::Nil, _) | (Eq, _, Value::Nil) | (Ne, Value::Nil, _) | (Ne, _, Value::Nil) => {
            Value::Nil
        }
        (Eq, a, b) => Bool(a == b),
        (Ne, a, b) => Bool(a != b),

        (Add, Int(a), Int(b)) => Int(a + b),
        (Sub, Int(a), Int(b)) => Int(a - b),
        (Mul, Int(a), Int(b)) => Int(a * b),
        // On integers `/` is `div`, as in Kind 2.
        (Div | IntDiv, Int(a), Int(b)) => Int(euclid(&a, &b)?.0),
        (Mod, Int(a), Int(b)) => Int(euclid(&a, &b)?.1),
        (Lt, Int(a), Int(b)) => Bool(a < b),
        (Le, Int(a), Int(b)) => Bool(a <= b),
        (Gt, Int(a), Int(b)) => Bool(a > b),
        (Ge, Int(a), Int(b)) => Bool(a >= b),

        (Add, Real(a), Real(b)) => Real(a + b),
        (Sub, Real(a), Real(b)) => Real(a - b),
        (Mul, Real(a), Real(b)) => Real(a * b),
        (Div, Real(a), Real(b)) => {
            if b.is_zero() {
                return Err("division by zero".to_owned());
            }
            Real(a / b)
        }
        (Lt, Real(a), Real(b)) => Bool(a < b),
        (Le, Real(a), Real(b)) => Bool(a <= b),
        (Gt, Real(a), Real(b)) => Bool(a > b),
        (Ge, Real(a), Real(b)) => Bool(a >= b),

        (And, Bool(a), Bool(b)) => Bool(a && b),
        (Or, Bool(a), Bool(b)) => Bool(a || b),
        (Xor, Bool(a), Bool(b)) => Bool(a != b),
        (Implies, Bool(a), Bool(b)) => Bool(!a || b),

        // An operand without a value: the result has none either.
        _ => Value::Nil,
    })
}

/// Euclidean division, as in SMT-LIB and Kind 2: the remainder is never
/// negative. `(-7) div 2 = -4`, `(-7) mod 2 = 1`, `7 div (-2) = -3`.
fn euclid(a: &BigInt, b: &BigInt) -> Result<(BigInt, BigInt), String> {
    if b.is_zero() {
        return Err("division by zero".to_owned());
    }
    let mut remainder = a % b;
    if remainder.is_negative() {
        remainder += b.abs();
    }
    let quotient = (a - &remainder) / b;
    Ok((quotient, remainder))
}
