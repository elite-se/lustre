//! The interpreter: runs a node step by step, without a solver.
//!
//! Like the encoder, the interpreter flattens the program: the root node and
//! every call below it become instances, each with its own memory. Every
//! instance advances in every step, whether its outputs are used or not. That
//! keeps the memory of a node inside an `if` branch that was not taken right.
//!
//! Values are computed on demand. A variable is computed when something needs
//! it, an input of a called node when the node needs it, and an equation with
//! several variables on the left one variable at a time. A program may
//! therefore feed an output of a call back into the same call, as long as no
//! output depends on itself within one step:
//!
//! ```lustre
//! (mode, out) = train(choice, signal);
//! signal = controller(out);
//! ```
//!
//! A step has two phases. The first computes the variables of the root node,
//! its assertions and its properties; `pre e` reads what was stored in the
//! previous step. The second evaluates the operand of every `pre` in every
//! instance and stores it for the next step. The split is necessary:
//! `x = pre y; y = x + 1;` is a valid program, and computing the operand `y`
//! while computing `x` would chase its own tail.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

use lustre_parser::ast::{self, BinaryOp, ExprKind, UnaryOp};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::contract::{self, Contracts};
use crate::encode::index_paths;
use crate::kind2::Feature;
use crate::types::{MachineType, Size, Type};
use crate::value::{Value, parse_real, wrap};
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
    machine: Machine<'a>,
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
        if root.imported {
            return Err(SimError::new(format!(
                "node `{node}` is imported: it has no body to run"
            )));
        }

        let mut program = Program {
            nodes,
            contracts: &analysis.contracts,
            global_constants: HashMap::new(),
            types: analysis
                .program
                .declarations
                .iter()
                .filter_map(|declaration| match declaration {
                    ast::Declaration::Type(ty) => {
                        Some((ty.name.name.as_str(), ty.definition.as_ref()?))
                    }
                    _ => None,
                })
                .collect(),
            expressions: &analysis.symbols.expressions,
            root_ranges: root_ranges(analysis, root),
            constraints: &analysis.program.constraints,
        };
        // A constant's value may name a value of an enumeration.
        for variant in analysis.symbols.variants.keys() {
            program
                .global_constants
                .insert(variant, Value::Enum(variant.clone()));
        }

        // The global constants, in declaration order, by an instance of no
        // node that calls what their values call.
        let values: Vec<&ast::Expr> = analysis
            .program
            .constants()
            .filter_map(|constant| constant.value.as_ref())
            .collect();
        let mut machine = Machine::new(program, None, values);
        for constant in analysis.program.constants() {
            let name = constant.name.name.as_str();
            let value = match (&constant.value, constants.get(name)) {
                (Some(expr), _) => machine.eval(0, expr)?,
                (None, Some(value)) => value.clone(),
                (None, None) => {
                    return Err(SimError::at(
                        format!("constant `{name}` has no value; the simulation needs one"),
                        constant.name.span,
                    ));
                }
            };
            machine.program.global_constants.insert(name, value);
        }

        Ok(Self {
            machine: Machine::new(machine.program, Some(root), body_exprs(root)),
        })
    }

    /// Runs one step. `inputs` holds one value per input, in declaration
    /// order.
    pub fn step(&mut self, inputs: &[Value]) -> Result<Step, SimError> {
        self.machine.step(inputs)
    }
}

/// The parts of the program that every node instance shares.
struct Program<'a> {
    nodes: HashMap<&'a str, &'a ast::Node>,
    /// Every contract, as a node without a body.
    contracts: &'a Contracts,
    global_constants: HashMap<&'a str, Value>,
    /// The definition of each named type, for the sizes of arrays.
    types: HashMap<&'a str, &'a ast::Type>,
    /// The type of every expression, for the order of the fields of a record.
    expressions: &'a HashMap<Span, Type>,
    /// The variables of the root that have a subrange to stay in: the
    /// declared type, and the type to check (see `in_range`).
    root_ranges: HashMap<&'a str, (&'a Type, Type)>,
    /// What the refinement types of the global constants require.
    constraints: &'a [ast::Constraint],
}

/// One copy of a node, with its memory: the root, or the target of one call.
struct Instance<'a> {
    /// `None` for the instance that computes the global constants.
    node: Option<&'a ast::Node>,
    /// The instance that calls this one, and the arguments of the call.
    caller: Option<(usize, &'a [ast::Expr])>,
    /// How the call is clocked: `activate` and `restart`.
    clock: Option<&'a ast::CallClock>,
    /// In this step: whether the instance takes a step, and whether it starts
    /// again; computed when first needed.
    clocking: Option<(bool, bool)>,
    /// Whether the instance has taken a step since it (re)started.
    started: bool,
    /// For each activated call, by its place: the outputs it gave in the
    /// last step of this instance, which it keeps until the node steps.
    held: HashMap<Span, Vec<Value>>,
    /// The instance behind each call, by the place of the call.
    calls: HashMap<Span, usize>,
    /// For each `pre` and `fby`, by its place in the source and, inside an
    /// indexed definition, the index of the element: the value of each
    /// component of its operand in the previous step.
    memory: HashMap<(Span, Vec<usize>), Vec<Value>>,
    /// The activated calls of this instance.
    activated: Vec<&'a ast::Expr>,
    /// The values of the node's own constants, once computed. They never
    /// change.
    constants: HashMap<&'a str, Value>,
    /// The equation that defines each variable, and the variable's position
    /// on the left-hand side.
    equations: HashMap<&'a str, (&'a ast::Equation, usize)>,
    /// The operand of every `pre` and the right-hand side of every `fby`, with
    /// the place of the operator: what phase 2 has to store.
    delayed: Vec<(Span, &'a ast::Expr, Option<&'a ast::Equation>)>,
    /// The inputs and variables computed so far in this step.
    values: HashMap<&'a str, Value>,
}

/// Every instance of a run, and what they share.
struct Machine<'a> {
    program: Program<'a>,
    /// The root comes first.
    instances: Vec<Instance<'a>>,
    steps_done: u64,
    /// The index variables of the indexed definition being computed, in
    /// order, and its instance: `i` in `A[i] = e`.
    bound: Option<(usize, Vec<(&'a str, usize)>)>,
    /// The variables being computed, by instance, to report a cycle instead
    /// of overflowing the stack.
    computing: HashSet<(usize, &'a str)>,
}

/// The variables of `root` that have a subrange, with the type to check. As
/// in Kind 2, an output is not checked where its interval analysis narrows
/// its range (feature `subrange-candidates`).
fn root_ranges<'a>(
    analysis: &'a Analysis,
    root: &'a ast::Node,
) -> HashMap<&'a str, (&'a Type, Type)> {
    let Some(types) = analysis.symbols.variables.get(&root.name.name) else {
        return HashMap::new();
    };
    let candidates = analysis.options.kind2(Feature::SubrangeCandidates);
    let mut ranges = HashMap::new();
    for decl in root.inputs.iter().chain(&root.outputs).chain(&root.locals) {
        let name = decl.name.name.as_str();
        let Some(declared) = types.get(name).filter(|ty| ty.has_range()) else {
            continue;
        };
        let is_output = root.outputs.iter().any(|output| output.name.name == name);
        let checked = if is_output && candidates {
            crate::intervals::checked_output(analysis, root, name, declared)
        } else {
            Some(declared.clone())
        };
        if let Some(ty) = checked {
            ranges.insert(name, (declared, ty));
        }
    }
    ranges
}

/// The expressions in the body of `node`, the values of its constants, the
/// bounds of its subranges, and, for a contract, its own expressions.
fn body_exprs(node: &ast::Node) -> Vec<&ast::Expr> {
    let items = node.body.iter().map(|item| match item {
        ast::Item::Equation(equation) => &equation.rhs,
        ast::Item::Assert(assert) => &assert.expr,
        ast::Item::Property(property) => &property.expr,
    });
    let constants = node
        .constants
        .iter()
        .filter_map(|constant| constant.value.as_ref());
    let mut exprs: Vec<&ast::Expr> = items.chain(constants).chain(node.type_exprs()).collect();
    if let Some(contract) = node
        .contract
        .as_ref()
        .filter(|_| contract::is_contract(&node.name.name))
    {
        contract.for_each_expr(&mut |expr| exprs.push(expr));
    }
    exprs
}

impl<'a> Machine<'a> {
    fn new(program: Program<'a>, root: Option<&'a ast::Node>, exprs: Vec<&'a ast::Expr>) -> Self {
        let mut machine = Self {
            program,
            instances: Vec::new(),
            steps_done: 0,
            bound: None,
            computing: HashSet::new(),
        };
        machine.instantiate(root, exprs, None);
        machine
    }

    /// Adds an instance of `node` and, below it, one instance per call in
    /// `exprs`. The program has no recursion, so this ends.
    fn instantiate(
        &mut self,
        node: Option<&'a ast::Node>,
        exprs: Vec<&'a ast::Expr>,
        caller: Option<(usize, &'a [ast::Expr])>,
    ) -> usize {
        let mut equations = HashMap::new();
        for item in node.map_or(&[][..], |node| &node.body) {
            if let ast::Item::Equation(equation) = item {
                for (position, target) in equation.lhs.iter().enumerate() {
                    equations.insert(target.name.as_str(), (equation, position));
                }
            }
        }
        // A `pre` inside an indexed definition remembers each element.
        let mut owners: HashMap<Span, &'a ast::Equation> = HashMap::new();
        for item in node.map_or(&[][..], |node| &node.body) {
            if let ast::Item::Equation(equation) = item
                && !equation.indices.is_empty()
            {
                equation.rhs.walk(&mut |part: &'a ast::Expr| {
                    owners.insert(part.span, equation);
                });
            }
        }
        let mut delayed = Vec::new();
        let mut calls = Vec::new();
        let mut activated = Vec::new();
        for expr in &exprs {
            expr.walk(&mut |expr: &'a ast::Expr| match &expr.kind {
                ExprKind::Unary {
                    op: UnaryOp::Pre,
                    operand,
                    ..
                } => delayed.push((expr.span, operand.as_ref(), owners.get(&expr.span).copied())),
                ExprKind::Binary {
                    op: BinaryOp::Fby,
                    rhs,
                    ..
                } => delayed.push((expr.span, rhs.as_ref(), owners.get(&expr.span).copied())),
                ExprKind::Call {
                    callee,
                    args,
                    clock,
                } => {
                    calls.push((
                        expr.span,
                        callee.name.as_str(),
                        args.as_slice(),
                        clock.as_deref(),
                    ));
                    if clock.as_ref().is_some_and(|clock| clock.every.is_some()) {
                        activated.push(expr);
                    }
                }
                _ => {}
            });
        }

        let index = self.instances.len();
        self.instances.push(Instance {
            node,
            caller,
            clock: None,
            clocking: None,
            started: false,
            held: HashMap::new(),
            activated,
            calls: HashMap::new(),
            memory: HashMap::new(),
            constants: HashMap::new(),
            equations,
            delayed,
            values: HashMap::new(),
        });
        for (span, callee, args, clock) in calls {
            if let Some(&target) = self.program.nodes.get(callee) {
                let child = self.instantiate(Some(target), body_exprs(target), Some((index, args)));
                self.instances[child].clock = clock;
                self.instances[index].calls.insert(span, child);
            }
        }
        // A node's contract is an instance of its own, given the node's
        // inputs and outputs, and so is every contract that a contract
        // imports. They are found by their place: the contract's, the import's.
        let contracts = self.program.contracts;
        let Some(node) = node else {
            return index;
        };
        if !contract::is_contract(&node.name.name)
            && let Some((own, arguments)) = contracts.of_node(&node.name.name)
        {
            let child = self.instantiate(Some(own), body_exprs(own), Some((index, arguments)));
            self.instances[index].calls.insert(own.span, child);
        }
        if let Some(contract) = node
            .contract
            .as_ref()
            .filter(|_| contract::is_contract(&node.name.name))
        {
            for import in contract.imports() {
                let Some(target) = contracts.declared(&import.contract.name) else {
                    continue;
                };
                let caller = Some((index, import.arguments.as_slice()));
                let child = self.instantiate(Some(target), body_exprs(target), caller);
                self.instances[index].calls.insert(import.span, child);
            }
        }
        index
    }

    /// The contract instances of the node in instance `index`: its own, and
    /// every one that they import.
    fn contracts_of(&self, index: usize) -> Vec<usize> {
        let Some(node) = self.instances[index].node else {
            return Vec::new();
        };
        let Some(contract) = &node.contract else {
            return Vec::new();
        };
        let mut found = Vec::new();
        let mut open: Vec<usize> = self.instances[index]
            .calls
            .get(&contract.span)
            .copied()
            .into_iter()
            .collect();
        while let Some(at) = open.pop() {
            found.push(at);
            let imports = self.instances[at]
                .node
                .and_then(|node| node.contract.as_ref())
                .into_iter()
                .flat_map(|contract| contract.imports());
            for import in imports {
                open.extend(self.instances[at].calls.get(&import.span).copied());
            }
        }
        found.sort_unstable();
        found
    }

    /// Whether mode `path` is active, read in the contract instance `index`:
    /// all its `require`s hold.
    fn mode_active(&mut self, index: usize, path: &'a [ast::Ident]) -> Result<Value, SimError> {
        let mut at = index;
        let (last, steps) = path
            .split_last()
            .ok_or_else(|| SimError::new("an empty mode reference"))?;
        for step in steps {
            let import = self.instances[at]
                .node
                .and_then(|node| node.contract.as_ref())
                .and_then(|contract| {
                    contract
                        .imports()
                        .find(|import| import.contract.name == step.name)
                });
            at = import
                .and_then(|import| self.instances[at].calls.get(&import.span).copied())
                .ok_or_else(|| {
                    SimError::at(format!("no imported contract `{}`", step.name), step.span)
                })?;
        }
        let mode = self.instances[at]
            .node
            .and_then(|node| node.contract.as_ref())
            .and_then(|contract| contract.modes().find(|mode| mode.name.name == last.name))
            .ok_or_else(|| SimError::at(format!("no mode `{}`", last.name), last.span))?;
        self.requires(at, mode)
    }

    /// Whether every `require` of `mode` holds in instance `index`. No value
    /// if one has none and none is false.
    fn requires(&mut self, index: usize, mode: &'a ast::Mode) -> Result<Value, SimError> {
        let mut all = Value::Bool(true);
        for require in &mode.requires {
            match self.eval(index, &require.expr)? {
                Value::Bool(false) => return Ok(Value::Bool(false)),
                Value::Bool(true) => {}
                _ => all = Value::Nil,
            }
        }
        Ok(all)
    }

    fn step(&mut self, inputs: &[Value]) -> Result<Step, SimError> {
        let node = self.instances[0]
            .node
            .expect("only a node instance is stepped");
        if inputs.len() != node.inputs.len() {
            return Err(SimError::new(format!(
                "node `{}` has {} inputs, and {} values were given",
                node.name.name,
                node.inputs.len(),
                inputs.len()
            )));
        }
        for instance in &mut self.instances {
            instance.values.clear();
            instance.clocking = None;
        }
        self.instances[0].values = node
            .inputs
            .iter()
            .map(|decl| decl.name.name.as_str())
            .zip(inputs.iter().cloned())
            .collect();

        // Phase 1: the variables, assertions and properties of the root.
        let mut properties = Vec::new();
        let mut failed_assertions = Vec::new();
        for item in &node.body {
            match item {
                ast::Item::Equation(equation) => {
                    for target in &equation.lhs {
                        self.variable(0, &target.name, target.span)?;
                    }
                }
                ast::Item::Assert(assert) => {
                    if self.eval(0, &assert.expr)? == Value::Bool(false) {
                        failed_assertions.push(assert.span);
                    }
                }
                ast::Item::Property(property) => {
                    properties.push((property.span, self.eval(0, &property.expr)?));
                }
            }
        }
        let mut read = |decls: &'a [ast::VarDecl]| {
            decls
                .iter()
                .map(|decl| self.variable(0, &decl.name.name, decl.name.span))
                .collect::<Result<Vec<_>, _>>()
        };
        let outputs = read(&node.outputs)?;
        let locals = read(&node.locals)?;

        // The contract of the root, as in Kind 2: its assumptions are about
        // the inputs, its guarantees and the `ensure`s of its modes are
        // checked.
        for at in self.contracts_of(0) {
            let Some(contract) = self.instances[at]
                .node
                .and_then(|node| node.contract.as_ref())
            else {
                continue;
            };
            for item in &contract.items {
                match item {
                    ast::ContractItem::Assume(condition) => {
                        if self.eval(at, &condition.expr)? == Value::Bool(false) {
                            failed_assertions.push(condition.span);
                        }
                    }
                    ast::ContractItem::Guarantee(condition) => {
                        properties.push((condition.span, self.eval(at, &condition.expr)?));
                    }
                    ast::ContractItem::Mode(mode) => {
                        let active = self.requires(at, mode)?;
                        for ensure in &mode.ensures {
                            let value = match active {
                                Value::Bool(false) => Value::Bool(true),
                                Value::Bool(true) => self.eval(at, &ensure.expr)?,
                                _ => Value::Nil,
                            };
                            properties.push((ensure.span, value));
                        }
                    }
                    _ => {}
                }
            }
        }

        // Subranges, as in Kind 2: the inputs are assumed to stay in theirs,
        // the outputs and local variables are checked.
        let values = inputs.iter().chain(&outputs).chain(&locals);
        let decls = node.inputs.iter().chain(&node.outputs).chain(&node.locals);
        for (position, (decl, value)) in decls.zip(values).enumerate() {
            let Some((ty, checked)) = self
                .program
                .root_ranges
                .get(decl.name.name.as_str())
                .cloned()
            else {
                continue;
            };
            let inside = self.in_range(ty, &checked, value)?;
            if position < node.inputs.len() {
                if !inside {
                    failed_assertions.push(decl.name.span);
                }
            } else {
                properties.push((decl.name.span, Value::Bool(inside)));
            }
        }

        // Refinement types, as in Kind 2: what the types of the inputs
        // require is assumed, that of the outputs, local variables and global
        // constants checked.
        for constraint in &node.constraints {
            match constraint.role {
                ast::Role::Input => {
                    if self.eval(0, &constraint.expr)? == Value::Bool(false) {
                        failed_assertions.push(constraint.variable.span);
                    }
                }
                ast::Role::Output | ast::Role::Local => {
                    properties.push((constraint.variable.span, self.eval(0, &constraint.expr)?));
                }
                ast::Role::Ghost | ast::Role::Constant => {}
            }
        }
        for constraint in self.program.constraints {
            properties.push((constraint.variable.span, self.eval(0, &constraint.expr)?));
        }

        // Phase 2: what `pre` and `fby` will read in the next step, in every
        // instance that takes a step, and what its activated calls keep.
        // Nothing is stored before everything is computed, since computing one
        // operand may read the memory of another instance. An instance that
        // starts again without a step forgets; one that does not step keeps
        // what it had.
        let mut next_memory = Vec::with_capacity(self.instances.len());
        for index in 0..self.instances.len() {
            let (active, restarted) = self.clocking(index)?;
            if !active {
                let instance = &self.instances[index];
                let kept = if restarted {
                    (HashMap::new(), HashMap::new(), false)
                } else {
                    (
                        instance.memory.clone(),
                        instance.held.clone(),
                        instance.started,
                    )
                };
                next_memory.push(kept);
                continue;
            }
            let mut held = HashMap::new();
            for at in 0..self.instances[index].activated.len() {
                let call = self.instances[index].activated[at];
                let outputs = (0..self.width(call))
                    .map(|component| self.component(index, call, component))
                    .collect::<Result<_, _>>()?;
                held.insert(call.span, outputs);
            }
            let mut memory = HashMap::with_capacity(self.instances[index].delayed.len());
            for delayed in 0..self.instances[index].delayed.len() {
                let (place, operand, owner) = self.instances[index].delayed[delayed];
                let paths = match (owner, self.instances[index].node) {
                    (Some(equation), Some(node)) => {
                        let sizes = self.equation_sizes(index, node, equation)?;
                        index_paths(&sizes)
                            .into_iter()
                            .map(|path| (path, Some(equation)))
                            .collect()
                    }
                    _ => vec![(Vec::new(), None)],
                };
                for (path, owner) in paths {
                    if let Some(equation) = owner {
                        self.bound = Some((index, bind(equation, &path)));
                    }
                    let components = (0..self.width(operand))
                        .map(|component| self.component(index, operand, component))
                        .collect::<Result<_, _>>();
                    self.bound = None;
                    memory.insert((place, path), components?);
                }
            }
            next_memory.push((memory, held, true));
        }
        for (instance, (memory, held, started)) in self.instances.iter_mut().zip(next_memory) {
            instance.memory = memory;
            instance.held = held;
            instance.started = started;
        }
        self.steps_done += 1;

        Ok(Step {
            outputs,
            locals,
            properties,
            failed_assertions,
        })
    }

    /// Whether `value`, of type `ty`, lies in the subranges of `ty`, with
    /// bounds read in the root. No value is in range: it has nothing to check.
    /// Where `checked` has a plain `int` instead of a subrange of `ty`, that
    /// subrange is not checked.
    fn in_range(&mut self, ty: &'a Type, checked: &Type, value: &Value) -> Result<bool, SimError> {
        match (ty, value) {
            (Type::Subrange(_), _) if *checked == Type::Int => Ok(true),
            (Type::Subrange(range), Value::Int(value)) => {
                for (bound, below) in [(&range.low, true), (&range.high, false)] {
                    let bound = match bound {
                        None => continue,
                        Some(Size::Known(bound)) => BigInt::from(*bound),
                        Some(Size::Symbolic(_, expr)) => match self.eval(0, expr)? {
                            Value::Int(bound) => bound,
                            _ => continue,
                        },
                    };
                    if (below && *value < bound) || (!below && *value > bound) {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            (Type::Array(element, _), Value::Array(elements)) => {
                let checked = match checked {
                    Type::Array(checked, _) => checked,
                    _ => element,
                };
                for element_value in elements {
                    if !self.in_range(element, checked, element_value)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            (Type::Record(record), Value::Record(fields)) => {
                let checked_fields = match checked {
                    Type::Record(checked) => checked.fields.iter().map(|(_, ty)| ty).collect(),
                    _ => record.fields.iter().map(|(_, ty)| ty).collect::<Vec<_>>(),
                };
                let parts = record.fields.iter().zip(checked_fields).zip(fields);
                for (((_, field_type), checked), (_, field_value)) in parts {
                    if !self.in_range(field_type, checked, field_value)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            _ => Ok(true),
        }
    }

    /// Whether instance `index` takes a step in this step, and whether it
    /// starts again: from its caller's, and the clocking of its call.
    fn clocking(&mut self, index: usize) -> Result<(bool, bool), SimError> {
        if let Some(known) = self.instances[index].clocking {
            return Ok(known);
        }
        let known = match self.instances[index].caller {
            None => (true, false),
            Some((caller, _)) => {
                let (mut active, mut restarted) = self.clocking(caller)?;
                if let Some(clock) = self.instances[index].clock {
                    if let Some(every) = &clock.every {
                        active = active && self.eval(caller, every)? == Value::Bool(true);
                    }
                    if let Some(restart) = &clock.restart {
                        restarted = restarted
                            || (active && self.eval(caller, restart)? == Value::Bool(true));
                    }
                }
                (active, restarted)
            }
        };
        self.instances[index].clocking = Some(known);
        Ok(known)
    }

    /// Whether this is the first step of instance `index` since it (re)started:
    /// where `->` takes its left side.
    fn first(&mut self, index: usize) -> Result<bool, SimError> {
        let (_, restarted) = self.clocking(index)?;
        Ok(restarted || !self.instances[index].started)
    }

    /// The value of `name` in instance `index`, computed if it is not known
    /// yet.
    fn variable(&mut self, index: usize, name: &str, span: Span) -> Result<Value, SimError> {
        let instance = &self.instances[index];
        if let Some(value) = instance
            .values
            .get(name)
            .or_else(|| instance.constants.get(name))
        {
            return Ok(value.clone());
        }
        let Some(node) = instance.node else {
            return self.global(name, span);
        };

        // An input of a called node: the argument, computed in the caller. A
        // contract is given its outputs too.
        let is_contract = contract::is_contract(&node.name.name);
        let outputs: &[ast::VarDecl] = if is_contract { &node.outputs } else { &[] };
        if let Some(position) = node
            .inputs
            .iter()
            .chain(outputs)
            .position(|decl| decl.name.name == name)
        {
            let Some(key) = node
                .inputs
                .iter()
                .chain(outputs)
                .nth(position)
                .map(|decl| decl.name.name.as_str())
            else {
                return Err(SimError::at(format!("`{name}` has no value"), span));
            };
            let Some((caller, args)) = instance.caller else {
                return Err(SimError::at(format!("input `{name}` has no value"), span));
            };
            let value = self.eval(caller, &args[position])?;
            self.instances[index].values.insert(key, value.clone());
            return Ok(value);
        }

        if let Some(constant) = node
            .constants
            .iter()
            .find(|constant| constant.name.name == name)
        {
            let Some(expr) = &constant.value else {
                return Err(SimError::at(
                    format!("constant `{name}` has no value"),
                    constant.name.span,
                ));
            };
            let value = self.eval(index, expr)?;
            let key = constant.name.name.as_str();
            self.instances[index].constants.insert(key, value.clone());
            return Ok(value);
        }

        // A ghost of a contract.
        if let Some(ghost) = node
            .contract
            .iter()
            .filter(|_| is_contract)
            .flat_map(|contract| contract.ghosts())
            .find(|ghost| ghost.name.name == name)
        {
            let key = ghost.name.name.as_str();
            if !self.computing.insert((index, key)) {
                return Err(SimError::at(
                    format!("`{name}` depends on itself within one step"),
                    span,
                ));
            }
            let value = self.eval(index, &ghost.value);
            self.computing.remove(&(index, key));
            let value = value?;
            self.instances[index].values.insert(key, value.clone());
            return Ok(value);
        }
        if node.imported && node.outputs.iter().any(|decl| decl.name.name == name) {
            let message = match crate::generated::written(&node.name.name) {
                Some(written) => {
                    format!("{written} has no body to run: the interpreter picks no value")
                }
                None => format!(
                    "node `{}` is imported: it has no body to run",
                    node.name.name
                ),
            };
            return Err(SimError::at(message, span));
        }

        let Some(&(equation, position)) = instance.equations.get(name) else {
            return self.global(name, span);
        };
        let key = equation.lhs[position].name.as_str();
        if !self.computing.insert((index, key)) {
            return Err(SimError::at(
                format!("`{name}` depends on itself within one step"),
                span,
            ));
        }
        // The index variables of a definition belong to its right-hand side,
        // not to the equations that it reads.
        let bound = self.bound.take();
        let value = if equation.indices.is_empty() {
            self.component(index, &equation.rhs, position)
        } else {
            self.indexed(index, node, equation)
        };
        self.bound = bound;
        self.computing.remove(&(index, key));
        let value = value?;
        self.instances[index].values.insert(key, value.clone());
        Ok(value)
    }

    /// `A[i][j] = e`: every element, in order, so that `e` can read the
    /// elements before it.
    fn indexed(
        &mut self,
        index: usize,
        node: &'a ast::Node,
        equation: &'a ast::Equation,
    ) -> Result<Value, SimError> {
        let target = &equation.lhs[0];
        let sizes = self.equation_sizes(index, node, equation)?;
        let key = target.name.as_str();
        let mut array = empty_array(&sizes);
        let mut path = vec![0usize; sizes.len()];
        let count: usize = sizes.iter().product();
        for _ in 0..count {
            // What is known so far, for `e` to read.
            self.instances[index].values.insert(key, array.clone());
            self.bound = Some((index, bind(equation, &path)));
            let element = self.component(index, &equation.rhs, 0);
            self.bound = None;
            set_element(&mut array, &path, element?);
            // The next index, the last one fastest.
            for position in (0..path.len()).rev() {
                path[position] += 1;
                if path[position] < sizes[position] {
                    break;
                }
                path[position] = 0;
            }
        }
        Ok(array)
    }

    /// The sizes of the array that `equation` defines element by element.
    fn equation_sizes(
        &mut self,
        index: usize,
        node: &'a ast::Node,
        equation: &'a ast::Equation,
    ) -> Result<Vec<usize>, SimError> {
        let target = &equation.lhs[0];
        let declared = node
            .outputs
            .iter()
            .chain(&node.locals)
            .find(|decl| decl.name.name == target.name)
            .ok_or_else(|| SimError::at("an indexed definition of no array", target.span))?;
        let mut sizes = Vec::new();
        for size in self.array_sizes(&declared.ty, equation.indices.len()) {
            let bound = self.bound.take();
            let value = self.eval(index, size);
            self.bound = bound;
            sizes.push(match value? {
                Value::Int(size) => size.to_usize().unwrap_or(0),
                _ => return Err(SimError::at("an array size has no value", size.span)),
            });
        }
        if sizes.len() != equation.indices.len() {
            return Err(SimError::at("indexed beyond the dimensions", target.span));
        }
        Ok(sizes)
    }

    /// The sizes of the first `depth` dimensions of an array type, outermost
    /// first, through named types.
    fn array_sizes(&self, ty: &'a ast::Type, depth: usize) -> Vec<&'a ast::Expr> {
        let mut sizes = Vec::new();
        let mut current = ty;
        // A chain of named types ends; a circular one was reported.
        for _ in 0..64 {
            if sizes.len() == depth {
                break;
            }
            match &current.kind {
                ast::TypeKind::Array(element, size) => {
                    sizes.push(size.as_ref());
                    current = element;
                }
                ast::TypeKind::Named(name) => match self.program.types.get(name.as_str()) {
                    Some(definition) => current = definition,
                    None => break,
                },
                _ => break,
            }
        }
        sizes
    }

    fn global(&self, name: &str, span: Span) -> Result<Value, SimError> {
        self.program
            .global_constants
            .get(name)
            .cloned()
            .ok_or_else(|| SimError::at(format!("`{name}` has no value"), span))
    }

    /// The value of `expr`: a tuple if it has several components.
    fn eval(&mut self, index: usize, expr: &'a ast::Expr) -> Result<Value, SimError> {
        match self.width(expr) {
            1 => self.component(index, expr, 0),
            width => Ok(Value::Tuple(
                (0..width)
                    .map(|component| self.component(index, expr, component))
                    .collect::<Result<_, _>>()?,
            )),
        }
    }

    /// How many values `expr` has: more than one for a tuple or a call of a
    /// node with several outputs.
    fn width(&self, expr: &ast::Expr) -> usize {
        match &expr.kind {
            ExprKind::Tuple(elements) => elements.iter().map(|element| self.width(element)).sum(),
            ExprKind::Call { callee, .. } => self
                .program
                .nodes
                .get(callee.name.as_str())
                .map_or(1, |node| node.outputs.len()),
            ExprKind::If { then_branch, .. } => self.width(then_branch),
            ExprKind::When { expr, .. } => self.width(expr),
            ExprKind::Merge { cases, .. } => cases.first().map_or(1, |case| self.width(&case.expr)),
            ExprKind::Unary {
                op: UnaryOp::Pre,
                operand,
                ..
            } => self.width(operand),
            ExprKind::Binary {
                op: BinaryOp::Arrow | BinaryOp::Fby,
                lhs,
                ..
            } => self.width(lhs),
            _ => 1,
        }
    }

    /// The value of component `component` of `expr`, counted from 0. Only the
    /// parts that this component needs are computed.
    fn component(
        &mut self,
        index: usize,
        expr: &'a ast::Expr,
        component: usize,
    ) -> Result<Value, SimError> {
        let remembered = |machine: &Self| {
            // Inside an indexed definition, the element being computed.
            let path: Vec<usize> = match &machine.bound {
                Some((instance, names)) if *instance == index => {
                    names.iter().map(|(_, at)| *at).collect()
                }
                _ => Vec::new(),
            };
            machine.instances[index]
                .memory
                .get(&(expr.span, path))
                .and_then(|values| values.get(component))
                .cloned()
                .unwrap_or(Value::Nil)
        };
        Ok(match &expr.kind {
            ExprKind::Bool(value) => Value::Bool(*value),
            ExprKind::Int(text) => Value::Int(text.parse().map_err(|_| bad_literal(expr))?),
            ExprKind::Real(text) => Value::Real(parse_real(text).ok_or_else(|| bad_literal(expr))?),
            // `any`, `choose` and `(e : T)` are generated calls by now.
            ExprKind::Error | ExprKind::Any { .. } | ExprKind::Ascription { .. } => Value::Nil,
            ExprKind::ModeRef(path) => self.mode_active(index, path)?,
            ExprKind::Name(name) => {
                let bound = match &self.bound {
                    Some((instance, names)) if *instance == index => names
                        .iter()
                        .find(|(bound, _)| *bound == name.as_str())
                        .map(|(_, at)| Value::Int(BigInt::from(*at))),
                    _ => None,
                };
                match bound {
                    Some(value) => value,
                    None => self.variable(index, name, expr.span)?,
                }
            }
            ExprKind::Index { array, index: at } => {
                let array = self.eval(index, array)?;
                let at = self.eval(index, at)?;
                match (array, at) {
                    // Outside the array, the element has no value; the prover
                    // lets it be anything.
                    (Value::Array(elements), Value::Int(at)) => at
                        .to_usize()
                        .and_then(|at| elements.get(at).cloned())
                        .unwrap_or(Value::Nil),
                    _ => Value::Nil,
                }
            }
            ExprKind::Array(elements) => Value::Array(
                elements
                    .iter()
                    .map(|element| self.eval(index, element))
                    .collect::<Result<_, _>>()?,
            ),
            // A tuple is a record whose fields are `0`, `1`, ...
            ExprKind::TupleValue(elements) => {
                let mut values = Vec::new();
                for (at, element) in elements.iter().enumerate() {
                    values.push((at.to_string(), self.eval(index, element)?));
                }
                Value::Record(values)
            }
            ExprKind::Update { value, assignments } => {
                let mut updated = self.eval(index, value)?;
                for assignment in assignments {
                    let new = self.eval(index, &assignment.value)?;
                    match (&mut updated, &assignment.target) {
                        (Value::Array(elements), ast::Target::Index(at)) => {
                            // Outside the array, nothing changes, as in the
                            // prover.
                            match self.eval(index, at)? {
                                Value::Int(at) => {
                                    if let Some(element) =
                                        at.to_usize().and_then(|at| elements.get_mut(at))
                                    {
                                        *element = new;
                                    }
                                }
                                _ => updated = Value::Nil,
                            }
                        }
                        (Value::Record(fields), ast::Target::Field(field)) => {
                            for (name, value) in fields.iter_mut() {
                                if *name == field.name {
                                    *value = new.clone();
                                }
                            }
                        }
                        _ => updated = Value::Nil,
                    }
                }
                updated
            }
            ExprKind::Field { record, field } => match self.eval(index, record)? {
                Value::Record(fields) => fields
                    .into_iter()
                    .find(|(name, _)| *name == field.name)
                    .map_or(Value::Nil, |(_, value)| value),
                _ => Value::Nil,
            },
            // The fields in the order the type declares them.
            ExprKind::Record { fields, .. } => {
                let Some(Type::Record(declared)) = self.program.expressions.get(&expr.span) else {
                    return Err(SimError::at("a record of no known type", expr.span));
                };
                let mut values = Vec::new();
                for (field, _) in &declared.fields {
                    let given = fields
                        .iter()
                        .find(|(name, _)| name.name == *field)
                        .ok_or_else(|| {
                            SimError::at(format!("no value for `{field}`"), expr.span)
                        })?;
                    values.push((field.clone(), self.eval(index, &given.1)?));
                }
                Value::Record(values)
            }
            ExprKind::Repeat { value, count } => {
                let value = self.eval(index, value)?;
                match self.eval(index, count)? {
                    Value::Int(count) => Value::Array(vec![value; count.to_usize().unwrap_or(0)]),
                    _ => Value::Nil,
                }
            }
            ExprKind::Tuple(elements) => {
                let mut offset = 0;
                for element in elements {
                    let width = self.width(element);
                    if component < offset + width {
                        return self.component(index, element, component - offset);
                    }
                    offset += width;
                }
                Value::Nil
            }
            // After a restart, as in the first step, `pre` has no value.
            ExprKind::Unary {
                op: UnaryOp::Pre, ..
            } => {
                if self.clocking(index)?.1 {
                    Value::Nil
                } else {
                    remembered(self)
                }
            }
            ExprKind::Unary { op, operand, .. } => unary(*op, self.eval(index, operand)?),
            ExprKind::Binary {
                op: BinaryOp::Fby,
                lhs,
                ..
            } => {
                if self.first(index)? {
                    self.component(index, lhs, component)?
                } else {
                    remembered(self)
                }
            }
            ExprKind::Binary {
                op: BinaryOp::Arrow,
                lhs,
                rhs,
                ..
            } => {
                let first = self.first(index)?;
                self.component(index, if first { lhs } else { rhs }, component)?
            }
            ExprKind::Binary {
                op,
                op_span,
                lhs,
                rhs,
            } => {
                let left = self.eval(index, lhs)?;
                let right = self.eval(index, rhs)?;
                binary(*op, left, right).map_err(|message| SimError::at(message, *op_span))?
            }
            ExprKind::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => match self.eval(index, condition)? {
                Value::Bool(true) => self.component(index, then_branch, component)?,
                Value::Bool(false) => self.component(index, else_branch, component)?,
                _ => Value::Nil,
            },
            ExprKind::Call { callee, clock, .. } => {
                let child = *self.instances[index].calls.get(&expr.span).ok_or_else(|| {
                    SimError::at(format!("unknown node `{}`", callee.name), callee.span)
                })?;
                // An activated node that does not step keeps its last outputs,
                // or gives its defaults before its first step.
                let activated = clock.as_ref().filter(|clock| clock.every.is_some());
                if let Some(clock) = activated
                    && !self.clocking(child)?.0
                {
                    if self.first(index)? {
                        return match clock.defaults.as_ref().and_then(|d| d.get(component)) {
                            Some(default) => self.component(index, default, 0),
                            None => Ok(Value::Nil),
                        };
                    }
                    return Ok(self.instances[index]
                        .held
                        .get(&expr.span)
                        .and_then(|outputs| outputs.get(component))
                        .cloned()
                        .unwrap_or(Value::Nil));
                }
                let node = self.instances[child]
                    .node
                    .expect("a call has a node instance");
                let output = &node.outputs[component].name;
                self.variable(child, &output.name, output.span)?
            }
            ExprKind::When { expr: sampled, .. } => self.component(index, sampled, component)?,
            ExprKind::Merge { on, cases } => {
                let value = self.variable(index, &on.name, on.span)?;
                let case = cases.iter().find(|case| match (&case.label, &value) {
                    (ast::ClockValue::True, Value::Bool(value)) => *value,
                    (ast::ClockValue::False, Value::Bool(value)) => !*value,
                    (ast::ClockValue::Variant(label), Value::Enum(value)) => label.name == *value,
                    _ => false,
                });
                match case {
                    Some(case) => self.component(index, &case.expr, component)?,
                    None => Value::Nil,
                }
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
        (UnaryOp::Neg, Value::Machine(machine, value)) => {
            Value::Machine(machine, wrap(machine, &-value))
        }
        // In two's complement, flipping every bit gives `-x - 1`.
        (UnaryOp::BitNot, Value::Machine(machine, value)) => {
            Value::Machine(machine, wrap(machine, &(-value - 1)))
        }
        (UnaryOp::ToInt, Value::Machine(_, value)) => Value::Int(value),
        (UnaryOp::ToMachine(machine), Value::Int(value) | Value::Machine(_, value)) => {
            Value::Machine(machine, wrap(machine, &value))
        }
        _ => Value::Nil,
    }
}

/// The index variables of `equation` at the element `path`.
fn bind<'a>(equation: &'a ast::Equation, path: &[usize]) -> Vec<(&'a str, usize)> {
    equation
        .indices
        .iter()
        .zip(path)
        .map(|(name, at)| (name.name.as_str(), *at))
        .collect()
}

/// An array of the given sizes, outermost first, with no values yet.
fn empty_array(sizes: &[usize]) -> Value {
    match sizes.split_first() {
        None => Value::Nil,
        Some((size, rest)) => Value::Array(vec![empty_array(rest); *size]),
    }
}

fn set_element(array: &mut Value, path: &[usize], element: Value) {
    match path.split_first() {
        None => *array = element,
        Some((at, rest)) => {
            if let Value::Array(elements) = array
                && let Some(inner) = elements.get_mut(*at)
            {
                set_element(inner, rest, element);
            }
        }
    }
}

/// `op` on two machine integers of type `machine`, as the bit vector
/// operators of SMT-LIB compute it: the result wraps around, `div` and `mod`
/// round towards zero, and a division by zero has the value SMT-LIB gives it,
/// as the prover does.
fn machine_binary(op: BinaryOp, machine: MachineType, a: BigInt, b: BigInt) -> Option<Value> {
    use BinaryOp::*;
    let word = |value: BigInt| Value::Machine(machine, wrap(machine, &value));
    Some(match op {
        Add => word(a + b),
        Sub => word(a - b),
        Mul => word(a * b),
        IntDiv | Div if b.is_zero() => {
            // All ones, read as the type reads it: -1, or the largest value.
            // A negative dividend gives 1 for signed types.
            if machine.signed && a.is_negative() {
                word(BigInt::one())
            } else {
                word(-BigInt::one())
            }
        }
        IntDiv | Div => word(&a / &b),
        Mod if b.is_zero() => word(a),
        Mod => word(&a % &b),
        Lt => Value::Bool(a < b),
        Le => Value::Bool(a <= b),
        Gt => Value::Bool(a > b),
        Ge => Value::Bool(a >= b),
        Lsh if b >= BigInt::from(machine.bits) => word(BigInt::zero()),
        Lsh => word(a << b.to_u32()?),
        Rsh if b >= BigInt::from(machine.bits) => word(if a.is_negative() {
            -BigInt::one()
        } else {
            BigInt::zero()
        }),
        // `>>` on a negative number rounds towards minus infinity, which
        // keeps the sign as an arithmetic shift does.
        Rsh => word(a >> b.to_u32()?),
        // `BigInt` takes negative numbers as two's complement, as the bits are.
        BitAnd => word(a & b),
        BitOr => word(a | b),
        _ => return None,
    })
}

fn binary(op: BinaryOp, left: Value, right: Value) -> Result<Value, String> {
    use BinaryOp::*;
    use Value::{Bool, Int, Real};
    if let (Value::Machine(machine, a), Value::Machine(_, b)) = (&left, &right)
        && !matches!(op, Eq | Ne)
    {
        return Ok(machine_binary(op, *machine, a.clone(), b.clone()).unwrap_or(Value::Nil));
    }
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

        (And | AndThen, Bool(a), Bool(b)) => Bool(a && b),
        (Or | OrElse, Bool(a), Bool(b)) => Bool(a || b),
        (Xor, Bool(a), Bool(b)) => Bool(a != b),
        (Implies | LazyImplies, Bool(a), Bool(b)) => Bool(!a || b),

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
