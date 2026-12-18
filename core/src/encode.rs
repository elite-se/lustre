//! Turns a node into SMT constraints over step-indexed variables.
//!
//! Every call of a node becomes its own instance with its own variables, so
//! the result is flat. Each variable `x` of each instance has one solver
//! constant per position: `path.x@k`. An equation `x = e` becomes
//! `path.x@k = [e at k]` for every position `k`.
//!
//! `pre e` at position `k` is `e` at position `k - 1`. At position 0 there is
//! no earlier position, so it is a fresh, unconstrained constant. That fits
//! both uses of an unrolling:
//!
//! - [`Mode::Initial`]: position 0 is the first step of a run. Lustre leaves
//!   `pre` undefined there, and Kind 2 lets it take any value. `a -> b` is `a`.
//! - [`Mode::Arbitrary`]: position 0 is some later step of a run, reached in
//!   an unknown way. Whatever came before is unknown, so any value is right.
//!   `a -> b` is `b` at every position.
//! - [`Mode::Step`]: position 0 is one step, the first or a later one, as
//!   [`FIRST`] says. Each `pre` reads a memory of the step before (see
//!   [`Memory`]). This is the transition relation of the node, one step at a
//!   time, for engines that look for an invariant.

use std::collections::{HashMap, HashSet};

use lustre_parser::ast::{self, BinaryOp, ExprKind, UnaryOp};

use crate::kind2::Feature;
use crate::prove::Kind;
use crate::smt::{Sort, Term, field_symbol, record_symbol, variant_symbol};
use crate::types::{Enum, MachineType, Size, Type};
use crate::value::parse_real;
use crate::{Analysis, Span};
use num_bigint::BigInt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Initial,
    Arbitrary,
    Step,
}

/// In [`Mode::Step`]: whether the step is the first of the run.
pub(crate) const FIRST: &str = "step.first";

/// In [`Mode::Step`]: a value that a step reads from the step before, with
/// the term that gives its value for the step after.
#[derive(Clone, Debug)]
pub(crate) struct Memory {
    pub name: String,
    pub sort: Sort,
    pub next: Term,
}

/// One copy of a node: the root, or the target of one call. The contract of
/// a node, and every contract that it imports, is an instance as well (see
/// [`crate::contract`]).
struct Instance<'a> {
    path: String,
    node: &'a ast::Node,
    /// For each call: the place of the call, its arguments, and the instance
    /// behind it.
    calls: Vec<(Span, &'a [ast::Expr], usize)>,
    /// For each contract that this instance has: what the contract's inputs
    /// and outputs stand for, and its instance.
    contracts: Vec<(&'a [ast::Expr], usize)>,
    /// For a contract: the contracts it imports, by name, and their instances.
    imports: Vec<(&'a str, usize)>,
    /// The node instance that this instance belongs to: itself for a node,
    /// the node whose contract it is part of for a contract.
    owner: usize,
    /// Whether the node is known by its contract alone: imported, or, as in
    /// Kind 2, an `opaque` node that is called.
    imported: bool,
    /// Whether the body counts: not for an imported node, nor for the root
    /// when its contract is analysed alone.
    body: bool,
    /// The instance that calls this one, or whose contract this is.
    caller: Option<usize>,
    /// How the call of this instance is clocked: `activate`, `restart`.
    clock: Option<&'a ast::CallClock>,
    /// Whether this instance or one that calls it is clocked: then it may
    /// skip steps, or start again, and its `pre` and `->` say so.
    clocked: bool,
}

impl Instance<'_> {
    fn is_contract(&self) -> bool {
        crate::contract::is_contract(&self.node.name.name)
    }

    /// The ghosts of a contract that a name can reach: not those that an
    /// input or output of the same name hides.
    fn ghosts(&self) -> impl Iterator<Item = &ast::Ghost> {
        let node = self.node;
        node.contract
            .iter()
            .filter(|_| self.is_contract())
            .flat_map(|contract| contract.ghosts())
            .filter(move |ghost| {
                !node
                    .inputs
                    .iter()
                    .chain(&node.outputs)
                    .any(|decl| decl.name.name == ghost.name.name)
            })
    }
}

/// What the items of a contract do: it depends on the node they belong to
/// (see [`crate::contract`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    /// The node analysed.
    Root,
    /// The node analysed, with its contract alone.
    RootContract,
    /// A node that is called, with its body.
    Called,
    /// An imported node that is called: its contract stands for its body.
    Imported,
}

/// A property of the root node or of a node that it calls. A node that is
/// called in several places has one property per instance.
pub(crate) struct Property<'a> {
    pub span: Span,
    pub name: Option<String>,
    pub kind: Kind,
    /// The instance whose terms the property reads.
    pub instance: usize,
    /// The node instance that the property belongs to; 0 is the root.
    pub owner: usize,
    check: Check<'a>,
}

/// What a property says.
enum Check<'a> {
    /// A property written in the program, or an assumption or a guarantee.
    Expr(&'a ast::Expr),
    /// A variable of a subrange type stays in its range.
    Range { variable: &'a str, ty: Type },
    /// While the mode is active, the `ensure` holds.
    Ensure {
        mode: &'a ast::Mode,
        ensure: &'a ast::Expr,
    },
    /// The mode is never active: false in a run that reaches the mode.
    Unreached(&'a ast::Mode),
    /// `expr` is false in the steps `first` to `last` of the instance, or
    /// from `first` on: false in a run that reaches `expr` there.
    Never {
        expr: &'a ast::Expr,
        first: usize,
        last: Option<usize>,
    },
    /// One of the modes is active.
    OneActive(Vec<&'a ast::Mode>),
}

/// A `pre` or `fby` of an instance, and the operand whose value it keeps.
pub(crate) struct Delayed<'a> {
    pub instance: usize,
    pub expr: &'a ast::Expr,
    pub operand: &'a ast::Expr,
    /// The indexed definition it is part of, if any: then it keeps a value
    /// per element.
    pub owner: Option<&'a ast::Equation>,
}

/// Names in the program paired with their names in the solver.
pub(crate) type Named = Vec<(String, String)>;

/// The flattened program: the root node and every instance below it.
pub(crate) struct System<'a> {
    analysis: &'a Analysis,
    instances: Vec<Instance<'a>>,
    pub properties: Vec<Property<'a>>,
    /// Whether the root's contract is analysed alone, without its body.
    contract_alone: bool,
    /// For each instance: whether slicing leaves it out (feature `slicing`).
    sliced: Vec<bool>,
}

/// What one position adds to the solver.
#[derive(Default)]
pub(crate) struct Position {
    pub declarations: Vec<(String, Sort)>,
    pub constraints: Vec<Term>,
}

impl<'a> System<'a> {
    /// The node `root` with everything it calls.
    pub(crate) fn new(analysis: &'a Analysis, root: &str) -> Result<Self, String> {
        Self::build(analysis, root, false)
    }

    /// The node `root` without its body: only its contract constrains its
    /// outputs. Its properties are the reachability of its modes and that one
    /// of them is active.
    pub(crate) fn contract_alone(analysis: &'a Analysis, root: &str) -> Result<Self, String> {
        Self::build(analysis, root, true)
    }

    fn build(analysis: &'a Analysis, root: &str, contract_alone: bool) -> Result<Self, String> {
        let nodes: HashMap<&str, &ast::Node> = analysis
            .program
            .nodes()
            .map(|node| (node.name.name.as_str(), node))
            .collect();
        let root = *nodes
            .get(root)
            .ok_or_else(|| format!("the program has no node `{root}`"))?;

        let mut system = System {
            analysis,
            instances: Vec::new(),
            properties: Vec::new(),
            contract_alone,
            sliced: Vec::new(),
        };
        system.instantiate(&nodes, root, root.name.name.clone(), None);
        // A caller comes before what it calls.
        for index in 0..system.instances.len() {
            let instance = &system.instances[index];
            let inherited = instance
                .caller
                .is_some_and(|caller| system.instances[caller].clocked);
            system.instances[index].clocked = instance.clock.is_some() || inherited;
        }
        system.sliced = vec![false; system.instances.len()];
        if analysis.options.kind2(crate::kind2::Feature::Slicing) && !contract_alone {
            system.slice();
        }
        let mut properties: Vec<Property<'a>> = system
            .instances
            .iter()
            .enumerate()
            .filter(|(_, each)| each.body)
            .flat_map(|(instance, each)| {
                each.node.body.iter().filter_map(move |item| {
                    let ast::Item::Property(property) = item else {
                        return None;
                    };
                    // As in Kind 2, a run reaches `p` if "never `p`" is false.
                    let never = |first, last| Check::Never {
                        expr: &property.expr,
                        first,
                        last,
                    };
                    let (kind, check) = match property.kind {
                        ast::PropertyKind::Invariant => {
                            (Kind::Property, Check::Expr(&property.expr))
                        }
                        ast::PropertyKind::Reachable(bound) => {
                            let (first, last) =
                                bound.map_or((0, None), |bound| (bound.first, bound.last));
                            (Kind::Reachable { first, last }, never(first, last))
                        }
                        ast::PropertyKind::Guard => (Kind::Guard, never(0, None)),
                    };
                    Some(Property {
                        span: property.span,
                        name: property.name.clone(),
                        kind,
                        instance,
                        owner: instance,
                        check,
                    })
                })
            })
            .collect();
        system.contract_properties(&mut properties);
        // Subranges, as in Kind 2: the outputs and local variables of the
        // root, and the inputs and outputs of every call, stay in their
        // ranges. The inputs of the root are assumed to (`position`). A
        // contract has the parameters of its node, and an imported node's
        // contract stands for what it computes.
        for (instance, each) in system.instances.iter().enumerate() {
            if !each.body {
                continue;
            }
            let node = each.node;
            let decls: Vec<&'a ast::VarDecl> = if instance == 0 {
                node.outputs.iter().chain(&node.locals).collect()
            } else {
                node.inputs.iter().chain(&node.outputs).collect()
            };
            for decl in decls {
                let name = decl.name.name.as_str();
                let Some(declared) = analysis
                    .symbols
                    .variables
                    .get(&node.name.name)
                    .and_then(|variables| variables.get(name))
                    .filter(|ty| ty.has_range())
                else {
                    continue;
                };
                // As in Kind 2, an output of the root is not checked where
                // its interval analysis narrows the range.
                let is_output = node.outputs.iter().any(|output| output.name.name == name);
                let ty = if instance == 0
                    && is_output
                    && analysis.options.kind2(Feature::SubrangeCandidates)
                {
                    match crate::intervals::checked_output(analysis, node, name, declared) {
                        Some(ty) => ty,
                        None => continue,
                    }
                } else {
                    declared.clone()
                };
                properties.push(Property {
                    span: decl.name.span,
                    name: Some(
                        crate::generated::ascription_text(analysis, node)
                            .unwrap_or_else(|| format!("{name} in {}", ty.range_text())),
                    ),
                    kind: Kind::Subrange,
                    instance,
                    owner: instance,
                    check: Check::Range {
                        variable: name,
                        ty: ty.clone(),
                    },
                });
            }
        }
        // Refinement types, as in Kind 2: what the type of a variable requires
        // is assumed of the inputs of the root and of the outputs of a called
        // imported node (`position`), and checked everywhere else: the other
        // variables of the root, the variables of every call, the ghosts of
        // the contracts that are checked, and the global constants.
        for (instance, each) in system.instances.iter().enumerate() {
            let checked_here = if each.is_contract() {
                matches!(system.role(each.owner), Role::Root | Role::Called)
            } else {
                each.body || (instance != 0 && each.imported)
            };
            if !checked_here {
                continue;
            }
            for constraint in &each.node.constraints {
                let assumed = match constraint.role {
                    ast::Role::Input => instance == 0,
                    ast::Role::Output => each.imported,
                    _ => false,
                };
                // A ghost is a variable of its contract's instance only.
                let elsewhere = (constraint.role == ast::Role::Ghost) != each.is_contract();
                if assumed || elsewhere {
                    continue;
                }
                properties.push(Property {
                    span: constraint.variable.span,
                    name: Some(crate::refine::name(
                        analysis,
                        each.node,
                        &constraint.variable,
                    )),
                    kind: Kind::Refinement,
                    instance,
                    owner: each.owner,
                    check: Check::Expr(&constraint.expr),
                });
            }
        }
        if system.instances[0].body {
            for constraint in &analysis.program.constraints {
                properties.push(Property {
                    span: constraint.variable.span,
                    name: Some(format!("constant {}", constraint.variable.name)),
                    kind: Kind::Refinement,
                    instance: 0,
                    owner: 0,
                    check: Check::Expr(&constraint.expr),
                });
            }
        }
        // What slicing leaves out has no properties.
        properties.retain(|property| !system.sliced[property.owner]);
        // The contract alone is analysed for its modes, nothing else.
        if contract_alone {
            properties.retain(|property| {
                property.owner == 0
                    && matches!(
                        property.kind,
                        Kind::ModeReachable { .. } | Kind::OneModeActive
                    )
            });
        }
        system.properties = properties;
        Ok(system)
    }

    /// Whether this is the root's contract alone, without its body.
    pub(crate) fn is_contract_alone(&self) -> bool {
        self.contract_alone || self.instances[0].imported
    }

    /// Leaves out every call of the root that nothing checked reads, as Kind
    /// 2 slices: the root's properties, assertions, contract and subrange
    /// checks are what is checked, and the equations they read, through any
    /// number of other equations. A call that is left out is left out with
    /// everything below it; a call that is kept is kept whole.
    fn slice(&mut self) {
        let root = self.instances[0].node;
        let analysis = self.analysis;
        let mut read: Vec<&str> = Vec::new();
        let mut kept_spans: Vec<Span> = Vec::new();
        let names_in = |expr: &'a ast::Expr, read: &mut Vec<&'a str>| {
            expr.walk(&mut |part: &'a ast::Expr| {
                if let ExprKind::Name(name) = &part.kind {
                    read.push(name);
                }
            });
        };
        for item in &root.body {
            match item {
                ast::Item::Assert(ast::Assert { expr, span })
                | ast::Item::Property(ast::Property { expr, span, .. }) => {
                    names_in(expr, &mut read);
                    kept_spans.push(*span);
                }
                ast::Item::Equation(_) => {}
            }
        }
        for bound in root.type_exprs() {
            names_in(bound, &mut read);
            kept_spans.push(bound.span);
        }
        // The contract reads the root's inputs and outputs by name.
        if let Some(contract) = &root.contract {
            contract.for_each_expr(&mut |part: &'a ast::Expr| {
                if let ExprKind::Name(name) = &part.kind {
                    read.push(name);
                }
            });
        }
        // A subrange of an output or a local variable is checked.
        let types = analysis.symbols.variables.get(&root.name.name);
        for decl in root.outputs.iter().chain(&root.locals) {
            if types
                .and_then(|types| types.get(&decl.name.name))
                .is_some_and(Type::has_range)
            {
                read.push(&decl.name.name);
            }
        }
        // Every equation that defines something read, read in turn. As in
        // Kind 2, a call of a node with an output in a subrange of constant
        // bounds is always kept: the subrange is checked.
        let equations: Vec<&'a ast::Equation> = root
            .body
            .iter()
            .filter_map(|item| match item {
                ast::Item::Equation(equation) => Some(equation),
                _ => None,
            })
            .collect();
        let ranged_output = |callee: &str| {
            let node = self
                .instances
                .iter()
                .map(|instance| instance.node)
                .find(|node| node.name.name == callee);
            let types = node.and_then(|node| analysis.symbols.variables.get(&node.name.name));
            node.zip(types).is_some_and(|(node, types)| {
                node.outputs
                    .iter()
                    .any(|decl| types.get(&decl.name.name).is_some_and(constant_range))
            })
        };
        let mut kept = vec![false; equations.len()];
        for (at, equation) in equations.iter().enumerate() {
            let mut calls_ranged = false;
            equation.rhs.walk(&mut |part| {
                if let ExprKind::Call { callee, .. } = &part.kind
                    && ranged_output(&callee.name)
                {
                    calls_ranged = true;
                }
            });
            if calls_ranged {
                kept[at] = true;
                kept_spans.push(equation.span);
                names_in(&equation.rhs, &mut read);
            }
        }
        while let Some(name) = read.pop() {
            for (at, equation) in equations.iter().enumerate() {
                if !kept[at] && equation.lhs.iter().any(|target| target.name == name) {
                    kept[at] = true;
                    kept_spans.push(equation.span);
                    names_in(&equation.rhs, &mut read);
                }
            }
        }
        // A call of the root outside everything kept is left out, with all
        // that it calls.
        let calls: Vec<(Span, usize)> = self.instances[0]
            .calls
            .iter()
            .map(|(span, _, child)| (*span, *child))
            .collect();
        for (span, child) in calls {
            let inside = kept_spans
                .iter()
                .any(|kept| kept.start <= span.start && span.end <= kept.end);
            if !inside {
                self.slice_below(child);
            }
        }
    }

    fn slice_below(&mut self, index: usize) {
        self.sliced[index] = true;
        let children: Vec<usize> = self.instances[index]
            .calls
            .iter()
            .map(|(_, _, child)| *child)
            .chain(
                self.instances[index]
                    .contracts
                    .iter()
                    .map(|(_, child)| *child),
            )
            .collect();
        for child in children {
            self.slice_below(child);
        }
    }

    /// What the items of the contract of the node in instance `owner` do.
    pub(crate) fn role(&self, owner: usize) -> Role {
        if owner == 0 {
            // An imported node has nothing but its contract.
            if self.contract_alone || self.instances[0].imported {
                Role::RootContract
            } else {
                Role::Root
            }
        } else if self.instances[owner].imported {
            Role::Imported
        } else {
            Role::Called
        }
    }

    /// The properties that contracts give, by the role of their node.
    fn contract_properties(&self, properties: &mut Vec<Property<'a>>) {
        for (instance, each) in self.instances.iter().enumerate() {
            if !each.is_contract() {
                continue;
            }
            let Some(contract) = &each.node.contract else {
                continue;
            };
            let owner = each.owner;
            let role = self.role(owner);
            let checked = matches!(role, Role::Root | Role::Called);
            let property =
                |kind: Kind, span: Span, name: Option<String>, check: Check<'a>| Property {
                    span,
                    name,
                    kind,
                    instance,
                    owner,
                    check,
                };
            for item in &contract.items {
                match item {
                    ast::ContractItem::Assume(condition)
                        if matches!(role, Role::Called | Role::Imported) =>
                    {
                        properties.push(property(
                            Kind::Assumption,
                            condition.span,
                            condition.name.clone(),
                            Check::Expr(&condition.expr),
                        ));
                    }
                    ast::ContractItem::Guarantee(condition) if checked => {
                        properties.push(property(
                            Kind::Guarantee,
                            condition.span,
                            condition.name.clone(),
                            Check::Expr(&condition.expr),
                        ));
                    }
                    ast::ContractItem::Mode(mode) => {
                        if checked {
                            for ensure in &mode.ensures {
                                properties.push(property(
                                    Kind::Ensure {
                                        mode: mode.name.name.clone(),
                                    },
                                    ensure.span,
                                    ensure.name.clone(),
                                    Check::Ensure {
                                        mode,
                                        ensure: &ensure.expr,
                                    },
                                ));
                            }
                        }
                        // A mode without a `require` is always active.
                        if role != Role::Imported && !mode.requires.is_empty() {
                            properties.push(property(
                                Kind::ModeReachable {
                                    mode: mode.name.name.clone(),
                                },
                                mode.span,
                                None,
                                Check::Unreached(mode),
                            ));
                        }
                    }
                    _ => {}
                }
            }
            let modes: Vec<&'a ast::Mode> = contract.modes().collect();
            if role == Role::RootContract && !modes.is_empty() {
                properties.push(property(
                    Kind::OneModeActive,
                    contract.span,
                    None,
                    Check::OneActive(modes),
                ));
            }
        }
    }

    /// The contract instance that property `index` reads, as a user names
    /// it: `None` for a property of a node.
    pub(crate) fn contract_of(&self, index: usize) -> Option<String> {
        let instance = &self.instances[self.properties[index].instance];
        instance
            .is_contract()
            .then(|| crate::contract::describe(&instance.node.name.name))
    }

    /// The symbols of position `k` that keep their value from step to step:
    /// the inputs of the root declared `const`.
    pub(crate) fn fixed_symbols(&self, k: usize) -> Vec<(String, Sort)> {
        let root = &self.instances[0];
        root.node
            .inputs
            .iter()
            .filter(|input| input.constant)
            .filter_map(|input| {
                let sort = self
                    .variable_type(root, &input.name.name)
                    .and_then(sort_of)?;
                Some((format!("{}.{}@{k}", root.path, input.name.name), sort))
            })
            .collect()
    }

    /// Whether instance `index` is a contract, or is called by one.
    pub(crate) fn in_contract(&self, index: usize) -> bool {
        let path = &self.instances[index].path;
        self.instances.iter().any(|instance| {
            instance.is_contract()
                && (path == &instance.path
                    || path
                        .strip_prefix(instance.path.as_str())
                        .is_some_and(|rest| rest.starts_with('/')))
        })
    }

    /// Whether the root's contract has modes, directly or through imports.
    pub(crate) fn analysis(&self) -> &'a Analysis {
        self.analysis
    }

    /// Whether some instance is clocked: activated or restarted.
    pub(crate) fn has_clocks(&self) -> bool {
        self.instances.iter().any(|instance| instance.clocked)
    }

    pub(crate) fn root_has_modes(&self) -> bool {
        self.instances.iter().any(|instance| {
            instance.owner == 0
                && instance.is_contract()
                && instance
                    .node
                    .contract
                    .as_ref()
                    .is_some_and(|contract| contract.modes().next().is_some())
        })
    }

    /// Adds an instance of `node` and of everything it calls. `owner` is the
    /// node instance whose contract `node` stands for, if it does.
    fn instantiate(
        &mut self,
        nodes: &HashMap<&str, &'a ast::Node>,
        node: &'a ast::Node,
        path: String,
        owner: Option<usize>,
    ) -> usize {
        let index = self.instances.len();
        let imported = node.imported || (node.opaque && index != 0);
        let body = !imported && !(index == 0 && self.contract_alone);
        self.instances.push(Instance {
            path: path.clone(),
            node,
            imported,
            calls: Vec::new(),
            contracts: Vec::new(),
            imports: Vec::new(),
            owner: owner.unwrap_or(index),
            body,
            caller: None,
            clock: None,
            clocked: false,
        });
        let contracts = &self.analysis.contracts;

        let mut calls = Vec::new();
        let mut collect = |expr: &'a ast::Expr| {
            if let ExprKind::Call {
                callee,
                args,
                clock,
            } = &expr.kind
            {
                calls.push((
                    expr.span,
                    callee.name.as_str(),
                    args.as_slice(),
                    clock.as_deref(),
                ));
            }
        };
        if body {
            for item in &node.body {
                match item {
                    ast::Item::Equation(equation) => equation.rhs.walk(&mut collect),
                    ast::Item::Assert(assert) => assert.expr.walk(&mut collect),
                    ast::Item::Property(property) => property.expr.walk(&mut collect),
                }
            }
        }
        for bound in node.type_exprs() {
            bound.walk(&mut collect);
        }
        let is_contract = crate::contract::is_contract(&node.name.name);
        if let Some(contract) = node.contract.as_ref().filter(|_| is_contract) {
            contract.for_each_expr(&mut collect);
        }
        for (span, callee, args, clock) in calls {
            if let Some(target) = nodes.get(callee) {
                let child = self.instantiate(
                    nodes,
                    target,
                    format!("{path}/{callee}@{}", span.start),
                    None,
                );
                self.instances[child].caller = Some(index);
                self.instances[child].clock = clock;
                self.instances[index].calls.push((span, args, child));
            }
        }

        // The node's own contract, given the node's inputs and outputs.
        if !is_contract && let Some((contract, arguments)) = contracts.of_node(&node.name.name) {
            let child = self.instantiate(nodes, contract, format!("{path}/contract"), Some(index));
            self.instances[child].caller = Some(index);
            self.instances[index].contracts.push((arguments, child));
        }
        // The contracts that a contract imports.
        if let Some(contract) = node.contract.as_ref().filter(|_| is_contract) {
            let owner = self.instances[index].owner;
            for import in contract.imports() {
                let name = import.contract.name.as_str();
                let Some(target) = contracts.declared(name) else {
                    continue;
                };
                let child = self.instantiate(
                    nodes,
                    target,
                    format!("{path}/{name}@{}", import.span.start),
                    Some(owner),
                );
                self.instances[child].caller = Some(index);
                self.instances[index]
                    .contracts
                    .push((&import.arguments, child));
                self.instances[index].imports.push((name, child));
            }
        }
        index
    }

    /// Every instance with its path and node; the root comes first.
    pub(crate) fn instances(&self) -> impl Iterator<Item = (&str, &'a ast::Node)> {
        self.instances
            .iter()
            .map(|instance| (instance.path.as_str(), instance.node))
    }

    /// Every `pre` and `fby` in the equations and assertions of every
    /// instance, with its operand: what a run remembers from one step to the
    /// next. Properties are left out; they do not change what a run does.
    pub(crate) fn delayed(&self) -> Vec<Delayed<'a>> {
        let mut delayed = Vec::new();
        for (instance, each) in self.instances.iter().enumerate() {
            // The bounds of subranges are read in every step, like assertions;
            // so are the ghosts and the assumptions of a contract.
            let bounds = each
                .node
                .type_exprs()
                .into_iter()
                .map(|bound| (bound, None));
            let contract = each
                .node
                .contract
                .iter()
                .filter(|_| each.is_contract())
                .flat_map(|contract| &contract.items)
                .filter_map(|item| match item {
                    ast::ContractItem::Ghost(ghost) => Some((&ghost.value, None)),
                    ast::ContractItem::Assume(condition) => Some((&condition.expr, None)),
                    _ => None,
                });
            let items = each.node.body.iter().filter_map(|item| match item {
                ast::Item::Equation(equation) => Some((
                    &equation.rhs,
                    (!equation.indices.is_empty()).then_some(equation),
                )),
                ast::Item::Assert(assert) => Some((&assert.expr, None)),
                ast::Item::Property(_) => None,
            });
            let items = items.filter(|_| each.body);
            for (expr, owner) in items.chain(bounds).chain(contract) {
                expr.walk(&mut |expr: &'a ast::Expr| match &expr.kind {
                    ExprKind::Unary {
                        op: UnaryOp::Pre,
                        operand,
                        ..
                    } => delayed.push(Delayed {
                        instance,
                        expr,
                        operand,
                        owner,
                    }),
                    ExprKind::Binary {
                        op: BinaryOp::Fby,
                        rhs,
                        ..
                    } => delayed.push(Delayed {
                        instance,
                        expr,
                        operand: rhs,
                        owner,
                    }),
                    _ => {}
                });
            }
        }
        delayed
    }

    /// Where the node of a property sits, as a chain of calls from the root:
    /// `top/counter@120`. `None` for the root itself.
    pub(crate) fn path_of(&self, property: &Property<'_>) -> Option<&str> {
        // A node generated for an expression is where the expression is.
        let mut owner = property.owner;
        while crate::is_generated(&self.instances[owner].node.name.name) {
            match self.instances[owner].caller {
                Some(caller) => owner = caller,
                None => break,
            }
        }
        (owner != 0).then(|| self.instances[owner].path.as_str())
    }

    /// The abstract types of the program, each of which is a solver sort.
    pub(crate) fn sorts(&self) -> Vec<String> {
        self.analysis
            .program
            .declarations
            .iter()
            .filter_map(|declaration| match declaration {
                ast::Declaration::Type(ty) if ty.definition.is_none() => Some(ty.name.name.clone()),
                _ => None,
            })
            .collect()
    }

    /// The enumerations of the program, each of which is a solver datatype.
    pub(crate) fn enums(&self) -> Vec<&Enum> {
        let mut enums: Vec<&Enum> = Vec::new();
        for enumeration in self.analysis.symbols.variants.values() {
            if !enums.iter().any(|known| known.name == enumeration.name) {
                enums.push(enumeration);
            }
        }
        enums
    }

    /// The record types of the program, each after the records its fields
    /// use: each is a solver datatype.
    pub(crate) fn records(&self) -> Vec<(String, Vec<(String, Sort)>)> {
        fn visit(ty: &Type, done: &mut Vec<String>, out: &mut Vec<(String, Vec<(String, Sort)>)>) {
            match ty {
                Type::Array(element, _) => visit(element, done, out),
                Type::Tuple(elements) => elements.iter().for_each(|ty| visit(ty, done, out)),
                Type::Record(record) if !done.contains(&record.name) => {
                    done.push(record.name.clone());
                    for (_, field) in &record.fields {
                        visit(field, done, out);
                    }
                    let fields = record
                        .fields
                        .iter()
                        .filter_map(|(name, ty)| Some((name.clone(), sort_of(ty)?)))
                        .collect();
                    out.push((record.name.clone(), fields));
                }
                _ => {}
            }
        }
        let symbols = &self.analysis.symbols;
        let mut done = Vec::new();
        let mut records = Vec::new();
        let types = symbols
            .variables
            .values()
            .flat_map(|variables| variables.values())
            .chain(symbols.constants.values())
            .chain(symbols.expressions.values());
        for ty in types {
            visit(ty, &mut done, &mut records);
        }
        records
    }

    /// An opaque node that the system calls and knows by its contract alone,
    /// if any: where the interpreter, which runs its body, may disagree.
    pub(crate) fn opaque_call(&self) -> Option<&'a str> {
        self.instances
            .iter()
            .zip(&self.sliced)
            .find(|(instance, sliced)| instance.imported && instance.node.opaque && !**sliced)
            .map(|(instance, _)| instance.node.name.name.as_str())
    }

    /// The imported functions that the system calls, as Kind 2 reads them:
    /// one uninterpreted function per output, of the sorts of the inputs, so
    /// that the same inputs give the same outputs, in every call and step.
    pub(crate) fn functions(&self) -> Vec<(String, Vec<Sort>, Sort)> {
        let mut functions: Vec<(String, Vec<Sort>, Sort)> = Vec::new();
        for instance in self.instances.iter().skip(1) {
            let node = instance.node;
            if !is_imported_function(instance) {
                continue;
            }
            let sort = |decl: &ast::VarDecl| {
                self.variable_type(instance, &decl.name.name)
                    .and_then(sort_of)
            };
            let Some(inputs) = node.inputs.iter().map(sort).collect::<Option<Vec<Sort>>>() else {
                continue;
            };
            for output in &node.outputs {
                let name = function_symbol(&node.name.name, &output.name.name);
                if functions.iter().any(|(known, _, _)| *known == name) {
                    continue;
                }
                if let Some(result) = sort(output) {
                    functions.push((name, inputs.clone(), result));
                }
            }
        }
        functions
    }

    /// The global constants without a value: one solver constant each, the
    /// same at every position.
    pub(crate) fn free_constants(&self) -> Vec<(String, String, Sort)> {
        self.analysis
            .program
            .constants()
            .filter(|constant| constant.value.is_none())
            .filter_map(|constant| {
                let name = &constant.name.name;
                let sort = sort_of(self.analysis.symbols.constants.get(name)?)?;
                Some((name.clone(), format!("const.{name}"), sort))
            })
            .collect()
    }

    /// The variables of the root node with their solver names at position
    /// `k`: the inputs, and then the outputs and the local variables.
    pub(crate) fn observed(&self, k: usize) -> (Named, Named) {
        let root = &self.instances[0];
        let names = |decls: &mut dyn Iterator<Item = &ast::VarDecl>| {
            decls
                .map(|decl| {
                    let name = &decl.name.name;
                    (name.clone(), format!("{}.{name}@{k}", root.path))
                })
                .collect()
        };
        let node = root.node;
        let locals: &[ast::VarDecl] = if root.body { &node.locals } else { &[] };
        (
            names(&mut node.inputs.iter()),
            names(&mut node.outputs.iter().chain(locals)),
        )
    }

    fn variable_type(&self, instance: &Instance<'_>, name: &str) -> Option<&Type> {
        let symbols = &self.analysis.symbols;
        symbols
            .variables
            .get(&instance.node.name.name)
            .and_then(|variables| variables.get(name))
            .or_else(|| symbols.constants.get(name))
    }
}

/// `a and b`, simplified where one side is a constant.
fn both(a: Term, b: Term) -> Term {
    match (a, b) {
        (Term::Bool(true), other) | (other, Term::Bool(true)) => other,
        (Term::Bool(false), _) | (_, Term::Bool(false)) => Term::Bool(false),
        (a, b) => Term::and(vec![a, b]),
    }
}

/// `a or b`, simplified where one side is a constant.
fn either(a: Term, b: Term) -> Term {
    match (a, b) {
        (Term::Bool(false), other) | (other, Term::Bool(false)) => other,
        (Term::Bool(true), _) | (_, Term::Bool(true)) => Term::Bool(true),
        (a, b) => Term::or(vec![a, b]),
    }
}

/// `a => b`, simplified where `a` is true.
fn implies(a: Term, b: Term) -> Term {
    match a {
        Term::Bool(true) => b,
        a => Term::App("=>", vec![a, b]),
    }
}

/// In [`Mode::Step`]: `first` in the first step, `later` in the others, per
/// component.
fn first_or_later(first: Vec<Term>, later: Vec<Term>) -> Vec<Term> {
    first
        .into_iter()
        .zip(later)
        .map(|(first, later)| Term::App("ite", vec![Term::var(FIRST), first, later]))
        .collect()
}

/// Whether `ty` has a subrange whose bounds are constants: known, or open.
fn constant_range(ty: &Type) -> bool {
    match ty {
        Type::Subrange(range) => [&range.low, &range.high]
            .into_iter()
            .all(|bound| !matches!(bound, Some(Size::Symbolic(..)))),
        Type::Array(element, _) => constant_range(element),
        Type::Record(record) => record.fields.iter().any(|(_, field)| constant_range(field)),
        _ => false,
    }
}

/// The bit vector operator of SMT-LIB for `op` on machine integers, if it
/// has its own.
fn bit_vector_symbol(op: BinaryOp, signed: bool) -> Option<&'static str> {
    Some(match (op, signed) {
        (BinaryOp::Add, _) => "bvadd",
        (BinaryOp::Sub, _) => "bvsub",
        (BinaryOp::Mul, _) => "bvmul",
        // Machine integers divide towards zero, as in Kind 2.
        (BinaryOp::IntDiv | BinaryOp::Div, true) => "bvsdiv",
        (BinaryOp::IntDiv | BinaryOp::Div, false) => "bvudiv",
        (BinaryOp::Mod, true) => "bvsrem",
        (BinaryOp::Mod, false) => "bvurem",
        (BinaryOp::Lt, true) => "bvslt",
        (BinaryOp::Lt, false) => "bvult",
        (BinaryOp::Le, true) => "bvsle",
        (BinaryOp::Le, false) => "bvule",
        (BinaryOp::Gt, true) => "bvsgt",
        (BinaryOp::Gt, false) => "bvugt",
        (BinaryOp::Ge, true) => "bvsge",
        (BinaryOp::Ge, false) => "bvuge",
        (BinaryOp::Lsh, _) => "bvshl",
        (BinaryOp::Rsh, true) => "bvashr",
        (BinaryOp::Rsh, false) => "bvlshr",
        (BinaryOp::BitAnd, _) => "bvand",
        (BinaryOp::BitOr, _) => "bvor",
        _ => return None,
    })
}

/// `int x` for a machine integer `x`: its value as a number.
fn to_integer(machine: MachineType, value: Term) -> Term {
    let unsigned = Term::App("bv2nat", vec![value.clone()]);
    if !machine.signed {
        return unsigned;
    }
    let zero = Term::Bits(machine, BigInt::from(0));
    let size = Term::Int(BigInt::from(1) << machine.bits);
    Term::App(
        "ite",
        vec![
            Term::App("bvslt", vec![value, zero]),
            Term::App("-", vec![unsigned.clone(), size]),
            unsigned,
        ],
    )
}

/// `int8 x` and the like: from an `int`, wrapped around, or from a machine
/// integer of the same sign, cut or extended.
fn to_machine(target: MachineType, sort: Option<Sort>, value: Term) -> Term {
    match (sort, value) {
        // A literal is converted here, so that the solver sees a constant.
        (_, Term::Int(literal)) => Term::Bits(target, crate::value::wrap(target, &literal)),
        (_, Term::App("-", negated)) if matches!(negated.as_slice(), [Term::Int(_)]) => {
            let Some(Term::Int(literal)) = negated.first() else {
                unreachable!("matched above")
            };
            Term::Bits(target, crate::value::wrap(target, &-literal))
        }
        (Some(Sort::BitVec(from)), value) => match from.bits.cmp(&target.bits) {
            std::cmp::Ordering::Equal => value,
            std::cmp::Ordering::Greater => converted(
                target,
                value.clone(),
                Term::Indexed("extract", vec![target.bits - 1, 0], vec![value]),
            ),
            std::cmp::Ordering::Less => {
                let extend = if from.signed {
                    "sign_extend"
                } else {
                    "zero_extend"
                };
                converted(
                    target,
                    value.clone(),
                    Term::Indexed(extend, vec![target.bits - from.bits], vec![value]),
                )
            }
        },
        (_, value) => converted(
            target,
            value.clone(),
            Term::Indexed("int2bv", vec![target.bits], vec![value]),
        ),
    }
}

/// A conversion as the solver gets it, `term`, and as people read it.
fn converted(to: MachineType, from: Term, term: Term) -> Term {
    Term::Converted {
        to,
        from: Box::new(from),
        term: Box::new(term),
    }
}

pub(crate) fn sort_of(ty: &Type) -> Option<Sort> {
    Some(match ty {
        Type::Bool => Sort::Bool,
        Type::Int | Type::Subrange(_) => Sort::Int,
        Type::Real => Sort::Real,
        Type::Abstract(name) => Sort::Uninterpreted(name.clone()),
        Type::Enum(enumeration) => Sort::Enum(enumeration.name.clone()),
        Type::Machine(machine) => Sort::BitVec(*machine),
        Type::Array(element, _) => Sort::Array(Box::new(sort_of(element)?)),
        Type::Record(record) => Sort::Record(record.name.clone()),
        Type::Tuple(_) | Type::Error => return None,
    })
}

/// A sequence of positions of a system, in one of the two modes.
pub(crate) struct Unrolling<'a> {
    system: &'a System<'a>,
    mode: Mode,
    /// Fresh constants that stand for `pre` at position 0, to be declared
    /// with the next position.
    pending: Vec<(String, Sort)>,
    declared: HashSet<String>,
    /// The index variables of the indexed definition being encoded, with the
    /// terms that stand for them: numbers, or the variables of a `forall`.
    bound: Vec<(String, Term)>,
    /// A counter for the names of the variables of `forall`.
    fresh: usize,
    /// In [`Mode::Step`] and [`Mode::Arbitrary`]: every memory so far, with
    /// what it keeps. The terms of the next values are made on demand: they
    /// can need memories of their own.
    memories: Vec<(String, Sort, Remembered<'a>)>,
    /// Whether a memory belongs to an indexed definition, with a value for
    /// every element: [`Unrolling::state_before`] has no term for it.
    indexed_memory: bool,
    /// Constraints that define the state of clocked instances, made while
    /// terms were made, to be asserted with the next position.
    pending_constraints: Vec<Term>,
}

/// What a memory keeps.
#[derive(Clone)]
enum Remembered<'a> {
    /// A component of the value of `expr` in an instance, for the `pre` or
    /// `fby` at `place`.
    Expr {
        instance: usize,
        place: Span,
        expr: &'a ast::Expr,
        component: usize,
    },
    /// Whether the assumptions of the imported node in an instance have held.
    Assumed(usize),
    /// Whether a clocked instance has taken a step since it (re)started.
    Started(usize),
    /// The steps that an instance has taken since it (re)started.
    Steps(usize),
    /// A component of the outputs that the activated call `call` in an
    /// instance keeps between the steps of its node.
    Held {
        instance: usize,
        call: &'a ast::Expr,
        component: usize,
    },
}

impl<'a> Unrolling<'a> {
    pub(crate) fn new(system: &'a System<'a>, mode: Mode) -> Self {
        Self {
            system,
            mode,
            pending: Vec::new(),
            declared: HashSet::new(),
            bound: Vec::new(),
            fresh: 0,
            memories: Vec::new(),
            indexed_memory: false,
            pending_constraints: Vec::new(),
        }
    }

    /// In [`Mode::Step`]: the memories that the terms made so far read, with
    /// the terms of their next values. The terms can read further memories,
    /// which come out of the next call; call it until nothing is new.
    pub(crate) fn memories(&mut self, known: usize) -> Result<Vec<Memory>, String> {
        let mut found = Vec::new();
        let mut at = known;
        while at < self.memories.len() {
            let (name, sort, remembered) = self.memories[at].clone();
            let next = self.remembered_at(remembered, 0)?;
            found.push(Memory { name, sort, next });
            at += 1;
        }
        Ok(found)
    }

    /// In [`Mode::Arbitrary`]: what the system remembers before position
    /// `k`, one term per memory; `None` if a memory belongs to an indexed
    /// definition. Two positions with equal values remember the same: the
    /// steps between them are a loop.
    ///
    /// Complete only once [`Unrolling::memories`] has found every memory: the
    /// value of a memory can read memories of its own.
    pub(crate) fn state_before(&mut self, k: usize) -> Result<Option<Vec<Term>>, String> {
        if self.indexed_memory {
            return Ok(None);
        }
        let mut state = Vec::new();
        for at in 0..self.memories.len() {
            let (name, _, remembered) = self.memories[at].clone();
            state.push(match k {
                0 => Term::var(name),
                k => self.remembered_at(remembered, k - 1)?,
            });
        }
        Ok(Some(state))
    }

    /// What a memory keeps after position `j`.
    fn remembered_at(&mut self, remembered: Remembered<'a>, j: usize) -> Result<Term, String> {
        match remembered {
            Remembered::Assumed(owner) => Ok(Term::var(self.assumed(owner, j))),
            Remembered::Started(instance) => self.started(instance, j),
            Remembered::Steps(instance) => self.step_count(instance, j),
            Remembered::Held {
                instance,
                call,
                component,
            } => self
                .held(instance, call, j)?
                .into_iter()
                .nth(component)
                .ok_or_else(|| "a call keeps no value".to_owned()),
            Remembered::Expr {
                instance,
                place,
                expr,
                component,
            } => {
                let values = if self.system.instances[instance].clocked {
                    self.latch(instance, place, expr, j)?
                } else {
                    self.term(instance, expr, j)?
                };
                values
                    .into_iter()
                    .nth(component)
                    .ok_or_else(|| "a memory has no value".to_owned())
            }
        }
    }

    /// The constraints that terms made since the last call need.
    pub(crate) fn take_pending_constraints(&mut self) -> Vec<Term> {
        std::mem::take(&mut self.pending_constraints)
    }

    /// A Boolean state variable of a clocked instance, declared and defined
    /// by `value` the first time it is asked for.
    fn state_var(
        &mut self,
        name: String,
        sort: Sort,
        value: impl FnOnce(&mut Self) -> Result<Term, String>,
    ) -> Result<Term, String> {
        let variable = Term::var(name.clone());
        if self.declared.insert(name.clone()) {
            self.pending.push((name, sort));
            let value = value(self)?;
            self.pending_constraints.push(variable.clone().eq(value));
        }
        Ok(variable)
    }

    /// A fresh value with no constraint: what `pre` reads after a restart.
    fn unknown(&mut self, name: String, sort: Sort) -> Term {
        if self.declared.insert(name.clone()) {
            self.pending.push((name.clone(), sort));
        }
        Term::var(name)
    }

    /// Whether instance `index` takes a step at position `k`: in every step
    /// of its caller, or where its activation's clock holds.
    fn act(&mut self, index: usize, k: usize) -> Result<Term, String> {
        let instance = &self.system.instances[index];
        let (Some(caller), true) = (instance.caller, instance.clocked) else {
            return Ok(Term::Bool(true));
        };
        let clock = instance.clock;
        let base = self.act(caller, k)?;
        match clock.and_then(|clock| clock.every.as_ref()) {
            Some(every) => {
                let every = self.term(caller, every, k)?.remove(0);
                Ok(both(base, every))
            }
            None => Ok(base),
        }
    }

    /// Whether instance `index` starts again at position `k`: where its
    /// caller does, or where its restart's clock holds in one of its steps.
    fn rst(&mut self, index: usize, k: usize) -> Result<Term, String> {
        let instance = &self.system.instances[index];
        let (Some(caller), true) = (instance.caller, instance.clocked) else {
            return Ok(Term::Bool(false));
        };
        let clock = instance.clock;
        let base = self.rst(caller, k)?;
        match clock.and_then(|clock| clock.restart.as_ref()) {
            Some(restart) => {
                let restart = self.term(caller, restart, k)?.remove(0);
                let act = self.act(index, k)?;
                Ok(either(base, both(restart, act)))
            }
            None => Ok(base),
        }
    }

    /// Whether clocked instance `index` has taken a step since it (re)started,
    /// after position `j`.
    fn started(&mut self, index: usize, j: usize) -> Result<Term, String> {
        let name = format!("{}.started@{j}", self.system.instances[index].path);
        self.state_var(name, Sort::Bool, |this| {
            let act = this.act(index, j)?;
            let rst = this.rst(index, j)?;
            let before = this.started_before(index, j)?;
            Ok(either(act, both(rst.negated(), before)))
        })
    }

    /// The same, before position `k`.
    fn started_before(&mut self, index: usize, k: usize) -> Result<Term, String> {
        if k > 0 {
            return self.started(index, k - 1);
        }
        if self.mode == Mode::Initial {
            return Ok(Term::Bool(false));
        }
        let name = format!("{}.started@before", self.system.instances[index].path);
        if self.declared.insert(name.clone()) {
            self.pending.push((name.clone(), Sort::Bool));
            self.memories
                .push((name.clone(), Sort::Bool, Remembered::Started(index)));
        }
        let before = Term::var(name);
        Ok(match self.mode {
            // Before the first step of a run, nothing has stepped.
            Mode::Step => both(Term::var(FIRST).negated(), before),
            _ => before,
        })
    }

    /// The step of instance `index` at position `k`, counted from 0 since it
    /// (re)started: Kind 2's counter for the bounds of `check reachable`.
    fn step_count(&mut self, index: usize, k: usize) -> Result<Term, String> {
        let name = format!("{}.steps@{k}", self.system.instances[index].path);
        self.state_var(name, Sort::Int, |this| {
            let first = this.first(index, k)?;
            let before = this.step_count_before(index, k)?;
            let next = Term::App("+", vec![before.clone(), Term::Int(BigInt::from(1))]);
            let count = Term::App("ite", vec![first, Term::Int(BigInt::from(0)), next]);
            // A clocked instance counts its own steps.
            let act = this.act(index, k)?;
            Ok(match act {
                Term::Bool(true) => count,
                act => Term::App("ite", vec![act, count, before]),
            })
        })
    }

    /// The same, before position `k`.
    fn step_count_before(&mut self, index: usize, k: usize) -> Result<Term, String> {
        if k > 0 {
            return self.step_count(index, k - 1);
        }
        // Before the first step of a run, any count: the first step counts 0.
        let name = format!("{}.steps@before", self.system.instances[index].path);
        if self.declared.insert(name.clone()) {
            self.pending.push((name.clone(), Sort::Int));
            if self.mode != Mode::Initial {
                self.memories
                    .push((name.clone(), Sort::Int, Remembered::Steps(index)));
            }
        }
        Ok(Term::var(name))
    }

    /// Whether position `k` is the first step of instance `index` since it
    /// (re)started: where `->` takes its left side.
    fn first(&mut self, index: usize, k: usize) -> Result<Term, String> {
        if !self.system.instances[index].clocked {
            return Ok(match (self.mode, k) {
                (Mode::Initial, 0) => Term::Bool(true),
                (Mode::Step, 0) => Term::var(FIRST),
                _ => Term::Bool(false),
            });
        }
        let rst = self.rst(index, k)?;
        let started = self.started_before(index, k)?;
        Ok(either(rst, started.negated()))
    }

    /// `pre` of `operand` at `place` in clocked instance `index`: its value
    /// in the last step of the instance, none after a restart.
    fn clocked_pre(
        &mut self,
        index: usize,
        place: Span,
        operand: &'a ast::Expr,
        k: usize,
    ) -> Result<Vec<Term>, String> {
        let before = self.latch_before(index, place, operand, k)?;
        let rst = self.rst(index, k)?;
        if rst == Term::Bool(false) {
            return Ok(before);
        }
        let path = self.system.instances[index].path.clone();
        let sorts = self.sorts(index, operand)?;
        let mut terms = Vec::new();
        for (component, (value, sort)) in before.into_iter().zip(sorts).enumerate() {
            let none = self.unknown(format!("{path}.nil@{}#{component}@{k}", place.start), sort);
            terms.push(Term::App("ite", vec![rst.clone(), none, value]));
        }
        Ok(terms)
    }

    /// The value that `pre` at `place` keeps, before position `k`.
    fn latch_before(
        &mut self,
        index: usize,
        place: Span,
        operand: &'a ast::Expr,
        k: usize,
    ) -> Result<Vec<Term>, String> {
        match k {
            0 => self.before_first(index, place, operand),
            k => self.latch(index, place, operand, k - 1),
        }
    }

    /// The value that `pre` at `place` keeps after position `j`: the
    /// operand's in a step of the instance, nothing after a restart without
    /// one, and what it kept before otherwise.
    fn latch(
        &mut self,
        index: usize,
        place: Span,
        operand: &'a ast::Expr,
        j: usize,
    ) -> Result<Vec<Term>, String> {
        if !self.bound.is_empty() {
            return Err(
                "a `pre` inside an indexed definition of an activated or restarted node \
                 is not supported"
                    .to_owned(),
            );
        }
        let path = self.system.instances[index].path.clone();
        let sorts = self.sorts(index, operand)?;
        let name = |component: usize| format!("{path}.latch@{}#{component}@{j}", place.start);
        if self.declared.contains(&name(0)) {
            return Ok((0..sorts.len()).map(|c| Term::var(name(c))).collect());
        }
        for (component, sort) in sorts.iter().enumerate() {
            self.declared.insert(name(component));
            self.pending.push((name(component), sort.clone()));
        }
        let act = self.act(index, j)?;
        let rst = self.rst(index, j)?;
        let now = self.term(index, operand, j)?;
        let before = self.latch_before(index, place, operand, j)?;
        let mut terms = Vec::new();
        for (component, ((now, before), sort)) in now.into_iter().zip(before).zip(sorts).enumerate()
        {
            let kept = if rst == Term::Bool(false) {
                before
            } else {
                let none =
                    self.unknown(format!("{path}.nil@{}#{component}@{j}", place.start), sort);
                Term::App("ite", vec![rst.clone(), none, before])
            };
            let value = Term::App("ite", vec![act.clone(), now, kept]);
            let variable = Term::var(name(component));
            self.pending_constraints.push(variable.clone().eq(value));
            terms.push(variable);
        }
        Ok(terms)
    }

    /// The outputs of the activated call `call` in instance `index` at
    /// position `k`: the node's in its steps, the defaults before its first,
    /// what it kept otherwise.
    fn activated(
        &mut self,
        index: usize,
        call: &'a ast::Expr,
        k: usize,
    ) -> Result<Vec<Term>, String> {
        let system = self.system;
        let child = system.instances[index]
            .calls
            .iter()
            .find(|(place, _, _)| *place == call.span)
            .map(|(_, _, child)| *child)
            .ok_or("an activated call cannot be resolved")?;
        let act = self.act(child, k)?;
        let before = self.held_before(index, call, k)?;
        let instance = &system.instances[child];
        Ok(instance
            .node
            .outputs
            .iter()
            .zip(before)
            .map(|(output, before)| {
                let own = Term::var(format!("{}.{}@{k}", instance.path, output.name.name));
                Term::App("ite", vec![act.clone(), own, before])
            })
            .collect())
    }

    /// What the activated call keeps before position `k`: its defaults in
    /// the first step of instance `index`, what it gave in the step before
    /// otherwise.
    fn held_before(
        &mut self,
        index: usize,
        call: &'a ast::Expr,
        k: usize,
    ) -> Result<Vec<Term>, String> {
        let ExprKind::Call {
            clock: Some(clock), ..
        } = &call.kind
        else {
            return Err("an activated call without a clock".to_owned());
        };
        let path = self.system.instances[index].path.clone();
        let sorts = self.sorts(index, call)?;
        let first = self.first(index, k)?;
        let mut defaults = Vec::new();
        for (component, sort) in sorts.iter().enumerate() {
            defaults.push(
                match clock.defaults.as_ref().and_then(|d| d.get(component)) {
                    Some(default) => self.term(index, default, k)?.remove(0),
                    // In a case of `merge`, only the node's own steps are read.
                    None => self.unknown(
                        format!("{path}.nodefault@{}#{component}@{k}", call.span.start),
                        sort.clone(),
                    ),
                },
            );
        }
        if first == Term::Bool(true) {
            return Ok(defaults);
        }
        let before: Vec<Term> = match k {
            0 => {
                let mut before = Vec::new();
                for (component, sort) in sorts.iter().enumerate() {
                    let name = format!("{path}.held@{}#{component}@before", call.span.start);
                    if self.declared.insert(name.clone()) {
                        self.pending.push((name.clone(), sort.clone()));
                        let remembered = Remembered::Held {
                            instance: index,
                            call,
                            component,
                        };
                        self.memories.push((name.clone(), sort.clone(), remembered));
                    }
                    before.push(Term::var(name));
                }
                before
            }
            k => self.held(index, call, k - 1)?,
        };
        if first == Term::Bool(false) {
            return Ok(before);
        }
        Ok(defaults
            .into_iter()
            .zip(before)
            .map(|(default, before)| Term::App("ite", vec![first.clone(), default, before]))
            .collect())
    }

    /// What the activated call gave at position `j`, as state variables.
    fn held(&mut self, index: usize, call: &'a ast::Expr, j: usize) -> Result<Vec<Term>, String> {
        let path = self.system.instances[index].path.clone();
        let sorts = self.sorts(index, call)?;
        let name = |component: usize| format!("{path}.held@{}#{component}@{j}", call.span.start);
        if self.declared.contains(&name(0)) {
            return Ok((0..sorts.len()).map(|c| Term::var(name(c))).collect());
        }
        for (component, sort) in sorts.iter().enumerate() {
            self.declared.insert(name(component));
            self.pending.push((name(component), sort.clone()));
        }
        let values = self.activated(index, call, j)?;
        let mut terms = Vec::new();
        for (component, value) in values.into_iter().enumerate() {
            let variable = Term::var(name(component));
            self.pending_constraints.push(variable.clone().eq(value));
            terms.push(variable);
        }
        Ok(terms)
    }

    /// Gives the index variables of an indexed definition these terms, for
    /// the terms that follow; an empty list unbinds them.
    pub(crate) fn bind(&mut self, bound: Vec<(String, Term)>) {
        self.bound = bound;
    }

    /// The declarations and constraints of position `k`. Positions must be
    /// asked for in order, starting at 0.
    pub(crate) fn position(&mut self, k: usize) -> Result<Position, String> {
        let system = self.system;
        let mut position = Position::default();

        for (index, instance) in system.instances.iter().enumerate() {
            let node = instance.node;
            let locals: &[ast::VarDecl] = if instance.body { &node.locals } else { &[] };
            let ghosts = instance.ghosts().map(|ghost| &ghost.name.name);
            let names = node
                .inputs
                .iter()
                .chain(&node.outputs)
                .chain(locals)
                .map(|decl| &decl.name.name)
                .chain(ghosts);
            for name in names {
                let sort = system
                    .variable_type(instance, name)
                    .and_then(sort_of)
                    .ok_or_else(|| format!("`{name}` has a type that the prover cannot handle"))?;
                position
                    .declarations
                    .push((format!("{}.{name}@{k}", instance.path), sort));
            }
            for ghost in instance.ghosts() {
                let value = self.term(index, &ghost.value, k)?.into_iter().next();
                let variable = Term::var(format!("{}.{}@{k}", instance.path, ghost.name.name));
                position
                    .constraints
                    .push(variable.eq(value.ok_or("a ghost has no value")?));
            }
            position
                .constraints
                .extend(self.contract_constraints(index, k)?);

            let body: &[ast::Item] = if instance.body { &node.body } else { &[] };
            for item in body {
                match item {
                    ast::Item::Equation(equation) if !equation.indices.is_empty() => {
                        position
                            .constraints
                            .extend(self.indexed(index, equation, k)?);
                    }
                    ast::Item::Equation(equation) => {
                        let values = self.term(index, &equation.rhs, k)?;
                        if values.len() != equation.lhs.len() {
                            return Err(
                                "an equation has a different number of values on its two sides"
                                    .to_owned(),
                            );
                        }
                        for (target, value) in equation.lhs.iter().zip(values) {
                            let variable =
                                Term::var(format!("{}.{}@{k}", instance.path, target.name));
                            position.constraints.push(variable.eq(value));
                        }
                    }
                    // An assertion is an assumption about the environment,
                    // unless slicing leaves its node out, as Kind 2 does.
                    // In a clocked instance, only in its steps.
                    ast::Item::Assert(assert) if !system.sliced[index] => {
                        let act = self.act(index, k)?;
                        for term in self.term(index, &assert.expr, k)? {
                            position.constraints.push(implies(act.clone(), term));
                        }
                    }
                    ast::Item::Assert(_) | ast::Item::Property(_) => {}
                }
            }

            // An imported function's outputs are its uninterpreted functions
            // of its inputs, in its steps.
            if index != 0 && is_imported_function(instance) {
                let act = self.act(index, k)?;
                let at = |name: &str| Term::var(format!("{}.{name}@{k}", instance.path));
                let inputs: Vec<Term> = instance
                    .node
                    .inputs
                    .iter()
                    .map(|input| at(&input.name.name))
                    .collect();
                for output in &instance.node.outputs {
                    let symbol = function_symbol(&instance.node.name.name, &output.name.name);
                    let value = if inputs.is_empty() {
                        Term::var(symbol)
                    } else {
                        Term::Call(symbol, inputs.clone())
                    };
                    position
                        .constraints
                        .push(implies(act.clone(), at(&output.name.name).eq(value)));
                }
            }

            // The inputs of every called node are its arguments here; the
            // inputs and outputs of a contract are what they stand for.
            let calls = instance
                .calls
                .iter()
                .map(|(_, args, child)| (*args, *child, false));
            let contracts = instance
                .contracts
                .iter()
                .map(|(args, child)| (*args, *child, true));
            for (args, child, contract) in calls.chain(contracts) {
                let child = &system.instances[child];
                let outputs: &[ast::VarDecl] = if contract { &child.node.outputs } else { &[] };
                for (param, arg) in child.node.inputs.iter().chain(outputs).zip(args) {
                    let value = self.term(index, arg, k)?.into_iter().next();
                    let variable = Term::var(format!("{}.{}@{k}", child.path, param.name.name));
                    position
                        .constraints
                        .push(variable.eq(value.ok_or("an argument has no value")?));
                }
            }

            // For a called imported node: whether its assumptions have held
            // so far, in this step and every one before.
            if index != 0 && system.role(index) == Role::Imported {
                position
                    .declarations
                    .push((self.assumed(index, k), Sort::Bool));
                let act = self.act(index, k)?;
                let mut held: Vec<Term> = self
                    .assumptions(index, k)?
                    .into_iter()
                    .map(|assumption| implies(act.clone(), assumption))
                    .collect();
                if node.kind == ast::NodeKind::Node {
                    held.push(match (k, self.mode) {
                        (0, Mode::Initial) => Term::Bool(true),
                        (0, Mode::Arbitrary) => {
                            let before = format!("{}.assumed@before", instance.path);
                            if self.declared.insert(before.clone()) {
                                position.declarations.push((before.clone(), Sort::Bool));
                                self.memories.push((
                                    before.clone(),
                                    Sort::Bool,
                                    Remembered::Assumed(index),
                                ));
                            }
                            Term::var(before)
                        }
                        (0, Mode::Step) => {
                            let before = format!("{}.assumed@before", instance.path);
                            if self.declared.insert(before.clone()) {
                                position.declarations.push((before.clone(), Sort::Bool));
                                self.memories.push((
                                    before.clone(),
                                    Sort::Bool,
                                    Remembered::Assumed(index),
                                ));
                            }
                            Term::or(vec![Term::var(FIRST), Term::var(before)])
                        }
                        (k, _) => Term::var(self.assumed(index, k - 1)),
                    });
                }
                position
                    .constraints
                    .push(Term::var(self.assumed(index, k)).eq(Term::and(held)));
            }
        }

        // The inputs of the root stay in their subranges: an assumption, as
        // in Kind 2.
        let root = &system.instances[0];
        for input in &root.node.inputs {
            let name = &input.name.name;
            if let Some(ty) = system.variable_type(root, name)
                && let Some(in_range) =
                    self.in_range(0, ty, Term::var(format!("{}.{name}@{k}", root.path)), k)?
            {
                position.constraints.push(in_range);
            }
        }

        // What the refinement types of the root's inputs require: an
        // assumption, as in Kind 2.
        for constraint in &root.node.constraints {
            if constraint.role == ast::Role::Input {
                position
                    .constraints
                    .extend(self.term(0, &constraint.expr, k)?);
            }
        }
        // The refinement types and subranges of the outputs of a called
        // imported node: guarantees, as in Kind 2, which hold in its steps
        // while its assumptions have.
        for (index, instance) in system.instances.iter().enumerate().skip(1) {
            if !instance.imported || instance.is_contract() {
                continue;
            }
            let act = self.act(index, k)?;
            let assumed = Term::var(self.assumed(index, k));
            let guarded = |term| implies(act.clone(), Term::App("=>", vec![assumed.clone(), term]));
            for constraint in &instance.node.constraints {
                if constraint.role == ast::Role::Output {
                    for term in self.term(index, &constraint.expr, k)? {
                        position.constraints.push(guarded(term));
                    }
                }
            }
            for output in &instance.node.outputs {
                let name = &output.name.name;
                let value = Term::var(format!("{}.{name}@{k}", instance.path));
                if let Some(ty) = system.variable_type(instance, name)
                    && let Some(in_range) = self.in_range(index, ty, value, k)?
                {
                    position.constraints.push(guarded(in_range));
                }
            }
        }

        // An input declared `const` keeps its value.
        if k > 0 {
            for input in root.node.inputs.iter().filter(|input| input.constant) {
                let at = |k: usize| Term::var(format!("{}.{}@{k}", root.path, input.name.name));
                position.constraints.push(at(k).eq(at(k - 1)));
            }
        }

        position.declarations.append(&mut self.pending);
        position.constraints.append(&mut self.pending_constraints);
        Ok(position)
    }

    /// The solver's name for whether the assumptions of the imported node in
    /// instance `owner` have held up to step `k`.
    fn assumed(&self, owner: usize, k: usize) -> String {
        format!("{}.assumed@{k}", self.system.instances[owner].path)
    }

    /// For the step before position 0, in [`Mode::Arbitrary`]: whether the
    /// assumptions of each called imported node have held so far. Once they
    /// are proved to hold in every step, the induction may take them as true.
    pub(crate) fn assumed_before(&self) -> Vec<(usize, Term)> {
        let system = self.system;
        (1..system.instances.len())
            .filter(|&owner| {
                system.role(owner) == Role::Imported
                    && !system.instances[owner].is_contract()
                    && system.instances[owner].node.kind == ast::NodeKind::Node
            })
            .map(|owner| {
                let name = format!("{}.assumed@before", system.instances[owner].path);
                (owner, Term::var(name))
            })
            .collect()
    }

    /// The assumptions of every contract of the node in instance `owner`,
    /// at position `k`.
    fn assumptions(&mut self, owner: usize, k: usize) -> Result<Vec<Term>, String> {
        let system = self.system;
        let mut terms = Vec::new();
        for (index, instance) in system.instances.iter().enumerate() {
            if instance.owner != owner || !instance.is_contract() {
                continue;
            }
            for item in instance
                .node
                .contract
                .iter()
                .flat_map(|contract| &contract.items)
            {
                if let ast::ContractItem::Assume(condition) = item {
                    terms.extend(self.term(index, &condition.expr, k)?);
                }
            }
        }
        Ok(terms)
    }

    /// What the contract in instance `index` constrains at position `k`,
    /// rather than checks: what is assumed, by the role of its node.
    fn contract_constraints(&mut self, index: usize, k: usize) -> Result<Vec<Term>, String> {
        let system = self.system;
        let instance = &system.instances[index];
        let Some(contract) = instance
            .node
            .contract
            .as_ref()
            .filter(|_| instance.is_contract())
        else {
            return Ok(Vec::new());
        };
        let role = system.role(instance.owner);
        // An imported node's guarantees hold while its assumptions have, in
        // the steps of a clocked one.
        let act = self.act(index, k)?;
        let guarded = |term: Term, this: &Self| match role {
            Role::Imported => implies(
                act.clone(),
                Term::App("=>", vec![Term::var(this.assumed(instance.owner, k)), term]),
            ),
            _ => term,
        };
        let mut terms = Vec::new();
        for item in &contract.items {
            match item {
                ast::ContractItem::Assume(condition)
                    if matches!(role, Role::Root | Role::RootContract) =>
                {
                    terms.extend(self.term(index, &condition.expr, k)?);
                }
                ast::ContractItem::Guarantee(condition)
                    if matches!(role, Role::RootContract | Role::Imported) =>
                {
                    for term in self.term(index, &condition.expr, k)? {
                        terms.push(guarded(term, self));
                    }
                }
                ast::ContractItem::Mode(mode)
                    if matches!(role, Role::RootContract | Role::Imported) =>
                {
                    let active = self.mode_active(index, mode, k)?;
                    for ensure in &mode.ensures {
                        for term in self.term(index, &ensure.expr, k)? {
                            let term = Term::App("=>", vec![active.clone(), term]);
                            terms.push(guarded(term, self));
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(terms)
    }

    /// Whether `mode` of the contract in instance `index` is active at
    /// position `k`: all its `require`s hold.
    fn mode_active(&mut self, index: usize, mode: &'a ast::Mode, k: usize) -> Result<Term, String> {
        let mut requires = Vec::new();
        for require in &mode.requires {
            requires.extend(self.term(index, &require.expr, k)?);
        }
        Ok(Term::and(requires))
    }

    /// `::m` or `::c::m`, read in instance `index`.
    fn mode_ref(&mut self, index: usize, path: &[ast::Ident], k: usize) -> Result<Term, String> {
        let system = self.system;
        let mut at = index;
        let (last, steps) = path.split_last().ok_or("an empty mode reference")?;
        for step in steps {
            at = system.instances[at]
                .imports
                .iter()
                .find(|(name, _)| *name == step.name)
                .map(|(_, child)| *child)
                .ok_or_else(|| format!("no imported contract `{}`", step.name))?;
        }
        let mode = system.instances[at]
            .node
            .contract
            .iter()
            .flat_map(|contract| contract.modes())
            .find(|mode| mode.name.name == last.name)
            .ok_or_else(|| format!("no mode `{}`", last.name))?;
        self.mode_active(at, mode, k)
    }

    /// `A[i][j] = e` at position `k`: one constraint per element if the sizes
    /// are known and small, one `forall` otherwise. Elements outside the
    /// sizes stay free, as in Kind 2.
    fn indexed(
        &mut self,
        index: usize,
        equation: &'a ast::Equation,
        k: usize,
    ) -> Result<Vec<Term>, String> {
        const MOST: i64 = 256;
        let system = self.system;
        let instance = &system.instances[index];
        let target = &equation.lhs[0];
        let array = Term::var(format!("{}.{}@{k}", instance.path, target.name));
        let mut ty: &'a Type = system
            .variable_type(instance, &target.name)
            .ok_or_else(|| format!("`{}` has no type", target.name))?;
        let mut sizes = Vec::new();
        for _ in &equation.indices {
            let Type::Array(element, size) = ty else {
                return Err(format!(
                    "`{}` has fewer dimensions than indices",
                    target.name
                ));
            };
            sizes.push(self.size_term(index, size, k)?);
            ty = element;
        }
        let known: Option<Vec<i64>> = sizes
            .iter()
            .map(|size| match size {
                Term::Int(size) => i64::try_from(size).ok(),
                _ => None,
            })
            .collect();
        let element = |indices: &[Term]| {
            indices.iter().fold(array.clone(), |array, index| {
                Term::App("select", vec![array, index.clone()])
            })
        };

        let small = known.as_ref().filter(|known| {
            known
                .iter()
                .try_fold(1i64, |all, size| all.checked_mul((*size).max(0)))
                .is_some_and(|count| count <= MOST)
        });
        let mut constraints = Vec::new();
        if let Some(known) = small {
            let sizes: Vec<usize> = known.iter().map(|size| (*size).max(0) as usize).collect();
            for path in index_paths(&sizes) {
                let indices: Vec<Term> =
                    path.iter().map(|at| Term::Int(BigInt::from(*at))).collect();
                self.bound = equation
                    .indices
                    .iter()
                    .zip(&indices)
                    .map(|(name, term)| (name.name.clone(), term.clone()))
                    .collect();
                let value = self.term(index, &equation.rhs, k);
                self.bound.clear();
                let value = value?.into_iter().next().ok_or("an element has no value")?;
                constraints.push(element(&indices).eq(value));
            }
            return Ok(constraints);
        }

        let names: Vec<String> = equation
            .indices
            .iter()
            .map(|_| {
                self.fresh += 1;
                format!("index!{}", self.fresh)
            })
            .collect();
        let indices: Vec<Term> = names.iter().map(|name| Term::var(name.clone())).collect();
        self.bound = equation
            .indices
            .iter()
            .zip(&indices)
            .map(|(name, term)| (name.name.clone(), term.clone()))
            .collect();
        let value = self.term(index, &equation.rhs, k);
        self.bound.clear();
        let value = value?.into_iter().next().ok_or("an element has no value")?;
        let in_range = indices
            .iter()
            .zip(&sizes)
            .flat_map(|(index, size)| {
                [
                    Term::App("<=", vec![Term::Int(BigInt::from(0)), index.clone()]),
                    Term::App("<", vec![index.clone(), size.clone()]),
                ]
            })
            .collect();
        let body = Term::App("=>", vec![Term::and(in_range), element(&indices).eq(value)]);
        let bound = names.into_iter().map(|name| (name, Sort::Int)).collect();
        constraints.push(Term::Forall(bound, Box::new(body)));
        Ok(constraints)
    }

    /// The number of elements of an array type, as a term.
    fn size_term(&mut self, index: usize, size: &'a Size, k: usize) -> Result<Term, String> {
        match size {
            Size::Known(size) => Ok(Term::Int(BigInt::from(*size))),
            Size::Symbolic(_, expr) => self
                .term(index, expr, k)?
                .into_iter()
                .next()
                .ok_or_else(|| "an array size has no value".to_owned()),
        }
    }

    /// `a = b` for values of type `ty`: arrays element by element within
    /// their size, everything else as the solver compares it.
    fn equal(
        &mut self,
        index: usize,
        ty: &'a Type,
        a: Term,
        b: Term,
        k: usize,
    ) -> Result<Term, String> {
        const MOST: i64 = 64;
        if let Type::Record(record) = ty {
            let mut equal = Vec::new();
            for (field, field_type) in &record.fields {
                let accessor = field_symbol(&record.name, field);
                let (x, y) = (
                    Term::Call(accessor.clone(), vec![a.clone()]),
                    Term::Call(accessor, vec![b.clone()]),
                );
                equal.push(self.equal(index, field_type, x, y, k)?);
            }
            return Ok(Term::and(equal));
        }
        let Type::Array(element, size) = ty else {
            return Ok(a.eq(b));
        };
        let size = self.size_term(index, size, k)?;
        let select = |array: &Term, at: Term| Term::App("select", vec![array.clone(), at]);
        if let Term::Int(known) = &size
            && let Ok(known) = i64::try_from(known)
            && known <= MOST
        {
            let mut equal = Vec::new();
            for at in 0..known.max(0) {
                let at = Term::Int(BigInt::from(at));
                equal.push(self.equal(
                    index,
                    element,
                    select(&a, at.clone()),
                    select(&b, at),
                    k,
                )?);
            }
            return Ok(Term::and(equal));
        }
        self.fresh += 1;
        let name = format!("index!{}", self.fresh);
        let at = Term::var(name.clone());
        let in_range = Term::and(vec![
            Term::App("<=", vec![Term::Int(BigInt::from(0)), at.clone()]),
            Term::App("<", vec![at.clone(), size]),
        ]);
        let same = self.equal(index, element, select(&a, at.clone()), select(&b, at), k)?;
        Ok(Term::Forall(
            vec![(name, Sort::Int)],
            Box::new(Term::App("=>", vec![in_range, same])),
        ))
    }

    /// Property `index` of the system at position `k`.
    pub(crate) fn property(&mut self, index: usize, k: usize) -> Result<Term, String> {
        let instance = self.system.properties[index].instance;
        let holds = self.unguarded_property(index, k)?;
        // A clocked instance is checked in its steps only, as in Kind 2.
        let act = self.act(instance, k)?;
        Ok(implies(act, holds))
    }

    fn unguarded_property(&mut self, index: usize, k: usize) -> Result<Term, String> {
        let property = &self.system.properties[index];
        let instance = property.instance;
        match &property.check {
            Check::Expr(expr) => {
                let term = self.term(instance, expr, k)?.into_iter().next();
                term.ok_or_else(|| "a property has no value".to_owned())
            }
            Check::Ensure { mode, ensure } => {
                let active = self.mode_active(instance, mode, k)?;
                let holds = self.term(instance, ensure, k)?.into_iter().next();
                let holds = holds.ok_or("an `ensure` has no value")?;
                Ok(Term::App("=>", vec![active, holds]))
            }
            Check::Unreached(mode) => Ok(self.mode_active(instance, mode, k)?.negated()),
            Check::Never { expr, first, last } => {
                let (first, last) = (*first, *last);
                let reached = self.term(instance, expr, k)?.into_iter().next();
                let mut never = vec![reached.ok_or("a property has no value")?.negated()];
                // Outside the steps, as Kind 2 counts them.
                if first > 0 || last.is_some() {
                    let step = self.step_count(instance, k)?;
                    if first > 0 {
                        let first = Term::Int(BigInt::from(first));
                        never.push(Term::App("<", vec![step.clone(), first]));
                    }
                    if let Some(last) = last {
                        let last = Term::Int(BigInt::from(last));
                        never.push(Term::App(">", vec![step, last]));
                    }
                }
                Ok(Term::or(never))
            }
            Check::OneActive(modes) => {
                let mut active = Vec::new();
                for mode in modes {
                    active.push(self.mode_active(instance, mode, k)?);
                }
                Ok(Term::or(active))
            }
            Check::Range { variable, ty } => {
                let path = &self.system.instances[instance].path;
                let value = Term::var(format!("{path}.{variable}@{k}"));
                Ok(self
                    .in_range(instance, ty, value, k)?
                    .unwrap_or(Term::Bool(true)))
            }
        }
    }

    /// That `value`, of type `ty`, lies in the subranges in `ty`: every
    /// element of an array within its size, every field of a record. `None`
    /// if `ty` has no subrange.
    fn in_range(
        &mut self,
        index: usize,
        ty: &'a Type,
        value: Term,
        k: usize,
    ) -> Result<Option<Term>, String> {
        const MOST: i64 = 64;
        if !ty.has_range() {
            return Ok(None);
        }
        match ty {
            Type::Subrange(range) => {
                let mut sides = Vec::new();
                if let Some(low) = &range.low {
                    sides.push(Term::App(
                        "<=",
                        vec![self.size_term(index, low, k)?, value.clone()],
                    ));
                }
                if let Some(high) = &range.high {
                    sides.push(Term::App(
                        "<=",
                        vec![value, self.size_term(index, high, k)?],
                    ));
                }
                Ok(Some(Term::and(sides)))
            }
            Type::Record(record) => {
                let mut fields = Vec::new();
                for (field, field_type) in &record.fields {
                    let read = Term::Call(field_symbol(&record.name, field), vec![value.clone()]);
                    fields.extend(self.in_range(index, field_type, read, k)?);
                }
                Ok(Some(Term::and(fields)))
            }
            Type::Array(element, size) => {
                let size = self.size_term(index, size, k)?;
                let select = |at: Term| Term::App("select", vec![value.clone(), at]);
                if let Term::Int(known) = &size
                    && let Ok(known) = i64::try_from(known)
                    && known <= MOST
                {
                    let mut elements = Vec::new();
                    for at in 0..known.max(0) {
                        let at = Term::Int(BigInt::from(at));
                        elements.extend(self.in_range(index, element, select(at), k)?);
                    }
                    return Ok(Some(Term::and(elements)));
                }
                self.fresh += 1;
                let name = format!("index!{}", self.fresh);
                let at = Term::var(name.clone());
                let within = Term::and(vec![
                    Term::App("<=", vec![Term::Int(BigInt::from(0)), at.clone()]),
                    Term::App("<", vec![at.clone(), size]),
                ]);
                let inside = self
                    .in_range(index, element, select(at), k)?
                    .unwrap_or(Term::Bool(true));
                Ok(Some(Term::Forall(
                    vec![(name, Sort::Int)],
                    Box::new(Term::App("=>", vec![within, inside])),
                )))
            }
            _ => Ok(None),
        }
    }

    /// Fresh constants that `property` introduced and that are not declared
    /// yet.
    pub(crate) fn take_pending(&mut self) -> Vec<(String, Sort)> {
        std::mem::take(&mut self.pending)
    }

    /// One fresh constant per component of `operand`, for a `pre` or `fby` at
    /// position 0.
    fn before_first(
        &mut self,
        instance: usize,
        place: Span,
        operand: &'a ast::Expr,
    ) -> Result<Vec<Term>, String> {
        let path = &self.system.instances[instance].path;
        let sorts = self.sorts(instance, operand)?;
        // Inside an indexed definition, `pre a[i - 1]` has a value of its own
        // for every index: an array of them, one dimension per index.
        let mut used: Vec<Term> = Vec::new();
        operand.walk(&mut |part| {
            if let ExprKind::Name(name) = &part.kind
                && let Some((_, term)) = self.bound.iter().find(|(bound, _)| bound == name)
                && !used.contains(term)
            {
                used.push(term.clone());
            }
        });
        let used: Vec<Term> = self
            .bound
            .iter()
            .filter(|(_, term)| used.contains(term))
            .map(|(_, term)| term.clone())
            .collect();
        if self.mode == Mode::Step && !used.is_empty() {
            return Err(
                "a `pre` inside an indexed definition has one memory per element, \
                 which the invariant engine does not handle yet"
                    .to_owned(),
            );
        }
        let mut terms = Vec::new();
        for (component, sort) in sorts.into_iter().enumerate() {
            let name = format!("{path}.pre@{}#{component}", place.start);
            let sort = used
                .iter()
                .fold(sort, |sort, _| Sort::Array(Box::new(sort)));
            if self.declared.insert(name.clone()) {
                self.pending.push((name.clone(), sort.clone()));
                if !used.is_empty() {
                    self.indexed_memory = true;
                } else if self.mode != Mode::Initial {
                    let remembered = Remembered::Expr {
                        instance,
                        place,
                        expr: operand,
                        component,
                    };
                    self.memories.push((name.clone(), sort, remembered));
                }
            }
            let term = used.iter().fold(Term::Var(name), |array, index| {
                Term::App("select", vec![array, index.clone()])
            });
            terms.push(term);
        }
        Ok(terms)
    }

    /// The value of `expr` in instance `index` at position `k`: one term per
    /// component.
    pub(crate) fn term(
        &mut self,
        index: usize,
        expr: &'a ast::Expr,
        k: usize,
    ) -> Result<Vec<Term>, String> {
        let system = self.system;
        let instance = &system.instances[index];
        let one = |term: Term| Ok(vec![term]);
        match &expr.kind {
            ExprKind::Bool(value) => one(Term::Bool(*value)),
            ExprKind::Int(text) => one(Term::Int(text.parse().map_err(|_| "not an integer")?)),
            ExprKind::Real(text) => one(Term::Real(parse_real(text).ok_or("not a real number")?)),
            // `any`, `choose` and `(e : T)` are generated calls by now.
            ExprKind::Error | ExprKind::Any { .. } | ExprKind::Ascription { .. } => {
                Err("the program has errors".to_owned())
            }
            ExprKind::ModeRef(path) => one(self.mode_ref(index, path, k)?),
            ExprKind::Name(name) if self.bound.iter().any(|(bound, _)| bound == name) => {
                let (_, term) = self
                    .bound
                    .iter()
                    .find(|(bound, _)| bound == name)
                    .expect("found above");
                one(term.clone())
            }
            ExprKind::Index { array, index: at } => {
                let array = self.term(index, array, k)?.remove(0);
                let at = self.term(index, at, k)?.remove(0);
                one(Term::App("select", vec![array, at]))
            }
            ExprKind::Array(elements) => {
                // Out of range, a literal array holds anything, as in Kind 2.
                let sort = self.sorts(index, expr)?.remove(0);
                let name = format!("{}.array@{}@{k}", instance.path, expr.span.start);
                if self.declared.insert(name.clone()) {
                    self.pending.push((name.clone(), sort));
                }
                let mut array = Term::var(name);
                for (at, element) in elements.iter().enumerate() {
                    let value = self.term(index, element, k)?.remove(0);
                    array = Term::App("store", vec![array, Term::Int(BigInt::from(at)), value]);
                }
                one(array)
            }
            ExprKind::Field { record, field } => {
                let Some(Type::Record(declared)) =
                    system.analysis.symbols.expressions.get(&record.span)
                else {
                    return Err("a field of something not a record".to_owned());
                };
                let value = self.term(index, record, k)?.remove(0);
                one(Term::Call(
                    field_symbol(&declared.name, &field.name),
                    vec![value],
                ))
            }
            ExprKind::TupleValue(elements) => {
                let Some(Type::Record(declared)) =
                    system.analysis.symbols.expressions.get(&expr.span)
                else {
                    return Err("a tuple of no known type".to_owned());
                };
                let mut values = Vec::new();
                for element in elements {
                    values.push(self.term(index, element, k)?.remove(0));
                }
                one(Term::Call(record_symbol(&declared.name), values))
            }
            ExprKind::Update { value, assignments } => {
                let mut updated = self.term(index, value, k)?.remove(0);
                for assignment in assignments {
                    let new = self.term(index, &assignment.value, k)?.remove(0);
                    updated = match &assignment.target {
                        ast::Target::Index(at) => {
                            let at = self.term(index, at, k)?.remove(0);
                            Term::App("store", vec![updated, at, new])
                        }
                        // A record or a tuple: built again, with the field.
                        ast::Target::Field(field) => {
                            let Some(Type::Record(declared)) =
                                system.analysis.symbols.expressions.get(&value.span)
                            else {
                                return Err("an update of no known record".to_owned());
                            };
                            let fields = declared
                                .fields
                                .iter()
                                .map(|(name, _)| match *name == field.name {
                                    true => new.clone(),
                                    false => Term::Call(
                                        field_symbol(&declared.name, name),
                                        vec![updated.clone()],
                                    ),
                                })
                                .collect();
                            Term::Call(record_symbol(&declared.name), fields)
                        }
                    };
                }
                one(updated)
            }
            ExprKind::Record { fields, .. } => {
                let Some(Type::Record(declared)) =
                    system.analysis.symbols.expressions.get(&expr.span)
                else {
                    return Err("a record of no known type".to_owned());
                };
                let mut values = Vec::new();
                for (field, _) in &declared.fields {
                    let (_, given) = fields
                        .iter()
                        .find(|(name, _)| name.name == *field)
                        .ok_or_else(|| format!("no value for field `{field}`"))?;
                    values.push(self.term(index, given, k)?.remove(0));
                }
                one(Term::Call(record_symbol(&declared.name), values))
            }
            ExprKind::Repeat { value, .. } => {
                let sort = self.sorts(index, expr)?.remove(0);
                let value = self.term(index, value, k)?.remove(0);
                one(Term::ConstArray(sort, Box::new(value)))
            }
            ExprKind::Name(name) => {
                let node = instance.node;
                let is_variable = node
                    .inputs
                    .iter()
                    .chain(&node.outputs)
                    .chain(&node.locals)
                    .any(|decl| &decl.name.name == name)
                    || instance.ghosts().any(|ghost| &ghost.name.name == name);
                if is_variable {
                    return one(Term::var(format!("{}.{name}@{k}", instance.path)));
                }
                let local = node
                    .constants
                    .iter()
                    .find(|constant| &constant.name.name == name);
                let global = || {
                    system
                        .analysis
                        .program
                        .constants()
                        .find(|constant| &constant.name.name == name)
                };
                match local.or_else(global) {
                    Some(ast::ConstDecl {
                        value: Some(value), ..
                    }) => self.term(index, value, k),
                    Some(_) => one(Term::var(format!("const.{name}"))),
                    None if system.analysis.symbols.variants.contains_key(name) => {
                        one(Term::var(variant_symbol(name)))
                    }
                    None => Err(format!("`{name}` is not declared")),
                }
            }
            ExprKind::Tuple(elements) => {
                let mut terms = Vec::new();
                for element in elements {
                    terms.extend(self.term(index, element, k)?);
                }
                Ok(terms)
            }
            ExprKind::Unary {
                op: UnaryOp::Pre,
                operand,
                ..
            } if instance.clocked => self.clocked_pre(index, expr.span, operand, k),
            ExprKind::Unary {
                op: UnaryOp::Pre,
                operand,
                ..
            } => match k {
                0 => self.before_first(index, expr.span, operand),
                _ => self.term(index, operand, k - 1),
            },
            ExprKind::Unary { op, operand, .. } => {
                let sort = self.sorts(index, operand)?.into_iter().next();
                let value = self.term(index, operand, k)?.remove(0);
                one(match (op, sort) {
                    (UnaryOp::Not, _) => value.negated(),
                    (UnaryOp::Neg, Some(Sort::BitVec(_))) => Term::App("bvneg", vec![value]),
                    (UnaryOp::Neg, _) => Term::App("-", vec![value]),
                    (UnaryOp::BitNot, _) => Term::App("bvnot", vec![value]),
                    (UnaryOp::ToInt, Some(Sort::Real)) => Term::App("to_int", vec![value]),
                    (UnaryOp::ToInt, Some(Sort::BitVec(machine))) => to_integer(machine, value),
                    (UnaryOp::ToReal, Some(Sort::Int)) => Term::App("to_real", vec![value]),
                    (UnaryOp::ToMachine(target), sort) => to_machine(*target, sort, value),
                    _ => value,
                })
            }
            ExprKind::Binary {
                op: op @ (BinaryOp::Arrow | BinaryOp::Fby),
                lhs,
                rhs,
                ..
            } if instance.clocked => {
                let first = self.first(index, k)?;
                let later = match op {
                    BinaryOp::Fby => self.clocked_pre(index, expr.span, rhs, k)?,
                    _ => self.term(index, rhs, k)?,
                };
                if first == Term::Bool(false) {
                    return Ok(later);
                }
                let first_values = self.term(index, lhs, k)?;
                if first == Term::Bool(true) {
                    return Ok(first_values);
                }
                Ok(first_values
                    .into_iter()
                    .zip(later)
                    .map(|(a, b)| Term::App("ite", vec![first.clone(), a, b]))
                    .collect())
            }
            ExprKind::Binary {
                op: BinaryOp::Arrow,
                lhs,
                rhs,
                ..
            } => match (self.mode, k) {
                (Mode::Initial, 0) => self.term(index, lhs, k),
                (Mode::Step, 0) => {
                    let first = self.term(index, lhs, k)?;
                    let later = self.term(index, rhs, k)?;
                    Ok(first_or_later(first, later))
                }
                _ => self.term(index, rhs, k),
            },
            ExprKind::Binary {
                op: BinaryOp::Fby,
                lhs,
                rhs,
                ..
            } => match (self.mode, k) {
                (Mode::Initial, 0) => self.term(index, lhs, k),
                (Mode::Arbitrary, 0) => self.before_first(index, expr.span, rhs),
                (Mode::Step, 0) => {
                    let first = self.term(index, lhs, k)?;
                    let later = self.before_first(index, expr.span, rhs)?;
                    Ok(first_or_later(first, later))
                }
                _ => self.term(index, rhs, k - 1),
            },
            ExprKind::Binary { op, lhs, rhs, .. } => {
                let sort = self.sorts(index, lhs)?.into_iter().next();
                let integers = sort == Some(Sort::Int);
                let left = self.term(index, lhs, k)?;
                let right = self.term(index, rhs, k)?;
                if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
                    // The types of the components, for arrays.
                    let types: Vec<&'a Type> =
                        match system.analysis.symbols.expressions.get(&lhs.span) {
                            Some(Type::Tuple(types)) => types.iter().collect(),
                            Some(ty) => vec![ty],
                            None => Vec::new(),
                        };
                    let mut parts = Vec::new();
                    for (component, (a, b)) in left.into_iter().zip(right).enumerate() {
                        parts.push(match types.get(component) {
                            Some(ty) => self.equal(index, ty, a, b, k)?,
                            None => a.eq(b),
                        });
                    }
                    let equal = Term::and(parts);
                    return one(if *op == BinaryOp::Eq {
                        equal
                    } else {
                        equal.negated()
                    });
                }
                let symbol = match (op, &sort) {
                    (_, Some(Sort::BitVec(machine))) => bit_vector_symbol(*op, machine.signed),
                    _ => None,
                };
                let symbol = match symbol {
                    Some(symbol) => symbol,
                    None => match op {
                        BinaryOp::Mul => "*",
                        // On integers `/` is `div`, as in Kind 2.
                        BinaryOp::Div if integers => "div",
                        BinaryOp::Div => "/",
                        BinaryOp::IntDiv => "div",
                        BinaryOp::Mod => "mod",
                        BinaryOp::Add => "+",
                        BinaryOp::Sub => "-",
                        BinaryOp::Lt => "<",
                        BinaryOp::Le => "<=",
                        BinaryOp::Gt => ">",
                        BinaryOp::Ge => ">=",
                        BinaryOp::And | BinaryOp::AndThen => "and",
                        BinaryOp::Or | BinaryOp::OrElse => "or",
                        BinaryOp::Xor => "xor",
                        BinaryOp::Implies | BinaryOp::LazyImplies => "=>",
                        BinaryOp::Lsh | BinaryOp::Rsh | BinaryOp::BitAnd | BinaryOp::BitOr => {
                            return Err(
                                "a bitwise operator on something not a machine integer".to_owned()
                            );
                        }
                        BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Arrow | BinaryOp::Fby => {
                            unreachable!("handled above")
                        }
                    },
                };
                let (left, right) = (left.into_iter().next(), right.into_iter().next());
                match (left, right) {
                    (Some(left), Some(right)) => one(Term::App(symbol, vec![left, right])),
                    _ => Err("an operand has no value".to_owned()),
                }
            }
            ExprKind::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => {
                let condition = self.term(index, condition, k)?.remove(0);
                let then_values = self.term(index, then_branch, k)?;
                let else_values = self.term(index, else_branch, k)?;
                Ok(then_values
                    .into_iter()
                    .zip(else_values)
                    .map(|(a, b)| Term::App("ite", vec![condition.clone(), a, b]))
                    .collect())
            }
            ExprKind::Call {
                clock: Some(clock), ..
            } if clock.every.is_some() => self.activated(index, expr, k),
            ExprKind::When { expr: sampled, .. } => self.term(index, sampled, k),
            ExprKind::Merge { on, cases } => {
                let clock = Term::var(format!("{}.{}@{k}", instance.path, on.name));
                let mut cases = cases.iter().rev();
                let last = cases.next().ok_or("a `merge` without cases")?;
                let mut values = self.term(index, &last.expr, k)?;
                for case in cases {
                    let holds = match &case.label {
                        ast::ClockValue::True => clock.clone(),
                        ast::ClockValue::False => clock.clone().negated(),
                        ast::ClockValue::Variant(variant) => {
                            clock.clone().eq(Term::var(variant_symbol(&variant.name)))
                        }
                    };
                    let these = self.term(index, &case.expr, k)?;
                    values = these
                        .into_iter()
                        .zip(values)
                        .map(|(a, b)| Term::App("ite", vec![holds.clone(), a, b]))
                        .collect();
                }
                Ok(values)
            }
            ExprKind::Call { callee, .. } => {
                let child = instance
                    .calls
                    .iter()
                    .find(|(place, _, _)| *place == expr.span)
                    .map(|(_, _, child)| &system.instances[*child])
                    .ok_or_else(|| format!("the call of `{}` cannot be resolved", callee.name))?;
                Ok(child
                    .node
                    .outputs
                    .iter()
                    .map(|output| Term::var(format!("{}.{}@{k}", child.path, output.name.name)))
                    .collect())
            }
        }
    }

    /// The sort of each component of `expr`.
    pub(crate) fn sorts(&self, index: usize, expr: &ast::Expr) -> Result<Vec<Sort>, String> {
        let system = self.system;
        let instance = &system.instances[index];
        Ok(match &expr.kind {
            ExprKind::Bool(_) | ExprKind::ModeRef(_) => vec![Sort::Bool],
            ExprKind::Int(_) => vec![Sort::Int],
            ExprKind::Real(_) => vec![Sort::Real],
            ExprKind::Error | ExprKind::Any { .. } | ExprKind::Ascription { .. } => {
                return Err("the program has errors".to_owned());
            }
            ExprKind::Name(name) if self.bound.iter().any(|(bound, _)| bound == name) => {
                vec![Sort::Int]
            }
            ExprKind::Name(name) => {
                let variant = system.analysis.symbols.variants.get(name);
                let sort = system
                    .variable_type(instance, name)
                    .and_then(sort_of)
                    .or_else(|| variant.map(|enumeration| Sort::Enum(enumeration.name.clone())));
                vec![
                    sort.ok_or_else(|| {
                        format!("`{name}` has a type that the prover cannot handle")
                    })?,
                ]
            }
            ExprKind::Tuple(elements) => {
                let mut sorts = Vec::new();
                for element in elements {
                    sorts.extend(self.sorts(index, element)?);
                }
                sorts
            }
            ExprKind::Index { array, .. } => match self.sorts(index, array)?.remove(0) {
                Sort::Array(element) => vec![*element],
                _ => return Err("an index into something not an array".to_owned()),
            },
            ExprKind::Array(elements) => {
                let element = elements.first().ok_or("an empty array")?;
                vec![Sort::Array(Box::new(self.sorts(index, element)?.remove(0)))]
            }
            ExprKind::Repeat { value, .. } => {
                vec![Sort::Array(Box::new(self.sorts(index, value)?.remove(0)))]
            }
            ExprKind::Field { .. }
            | ExprKind::Record { .. }
            | ExprKind::TupleValue(_)
            | ExprKind::Update { .. } => {
                let ty = system
                    .analysis
                    .symbols
                    .expressions
                    .get(&expr.span)
                    .ok_or("an expression of no known type")?;
                vec![sort_of(ty).ok_or("a type the prover cannot handle")?]
            }
            ExprKind::Unary { op, operand, .. } => match op {
                UnaryOp::Not => vec![Sort::Bool],
                UnaryOp::ToInt => vec![Sort::Int],
                UnaryOp::ToReal => vec![Sort::Real],
                UnaryOp::ToMachine(machine) => vec![Sort::BitVec(*machine)],
                UnaryOp::Neg | UnaryOp::BitNot | UnaryOp::Pre => self.sorts(index, operand)?,
            },
            ExprKind::Binary { op, lhs, .. } => match op {
                BinaryOp::Mul
                | BinaryOp::Div
                | BinaryOp::IntDiv
                | BinaryOp::Mod
                | BinaryOp::Add
                | BinaryOp::Sub
                | BinaryOp::Lsh
                | BinaryOp::Rsh
                | BinaryOp::BitAnd
                | BinaryOp::BitOr
                | BinaryOp::Arrow
                | BinaryOp::Fby => self.sorts(index, lhs)?,
                _ => vec![Sort::Bool],
            },
            ExprKind::If { then_branch, .. } => self.sorts(index, then_branch)?,
            ExprKind::When { expr, .. } => self.sorts(index, expr)?,
            ExprKind::Merge { cases, .. } => {
                let case = cases.first().ok_or("a `merge` without cases")?;
                self.sorts(index, &case.expr)?
            }
            ExprKind::Call { callee, .. } => {
                let signature = system
                    .analysis
                    .symbols
                    .nodes
                    .get(&callee.name)
                    .ok_or_else(|| format!("unknown node `{}`", callee.name))?;
                signature
                    .outputs
                    .iter()
                    .map(|(name, ty)| {
                        sort_of(ty).ok_or_else(|| {
                            format!("`{name}` has a type that the prover cannot handle")
                        })
                    })
                    .collect::<Result<_, _>>()?
            }
        })
    }
}

/// Every index of an array of the given sizes, outermost first, the last
/// index running fastest.
pub(crate) fn index_paths(sizes: &[usize]) -> Vec<Vec<usize>> {
    let mut paths = vec![Vec::new()];
    for size in sizes {
        paths = paths
            .into_iter()
            .flat_map(|path| {
                (0..*size).map(move |at| {
                    let mut longer = path.clone();
                    longer.push(at);
                    longer
                })
            })
            .collect();
    }
    paths
}

/// Whether an instance is a call of an imported function.
fn is_imported_function(instance: &Instance<'_>) -> bool {
    instance.imported && instance.node.kind == ast::NodeKind::Function && !instance.is_contract()
}

/// The solver's name for output `output` of imported function `function`.
fn function_symbol(function: &str, output: &str) -> String {
    format!("function {function}.{output}")
}
