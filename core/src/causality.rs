//! Finds what cannot be computed: a variable that needs its own value within
//! one step, and a node that contains itself.
//!
//! A dependency through a call is exact. For every node this pass works out
//! which inputs each output needs within the same step, so `(a, b) = f(b)` is
//! fine as long as `f` does not pass its input through to its second output.

use std::collections::{BTreeMap, BTreeSet};

use lustre_parser::ast::{self, BinaryOp, ExprKind, UnaryOp};

use crate::contract::{self, Contracts};
use crate::typecheck::Symbols;
use crate::{Diagnostic, Span, codes};

/// For each output of a node, the indices of the inputs that it needs within
/// the same step.
type Summary = Vec<BTreeSet<usize>>;

/// The variables that each component of a value needs within the same step.
/// A scalar has one component, a tuple one per element.
type Needs = Vec<BTreeSet<String>>;

pub(crate) fn check(
    program: &ast::Program,
    contracts: &Contracts,
    symbols: &Symbols,
    out: &mut Vec<Diagnostic>,
) {
    let nodes: BTreeMap<&str, &ast::Node> = program
        .nodes()
        .chain(contracts.nodes.values())
        .map(|node| (node.name.name.as_str(), node))
        .collect();

    let mut pass = Pass {
        nodes: &nodes,
        symbols,
        summaries: BTreeMap::new(),
        in_progress: Vec::new(),
        out,
    };
    for name in nodes.keys() {
        pass.summary_of(name);
    }
}

struct Pass<'a> {
    nodes: &'a BTreeMap<&'a str, &'a ast::Node>,
    symbols: &'a Symbols,
    /// `None` for a node that is part of a recursion.
    summaries: BTreeMap<String, Option<Summary>>,
    /// The chain of nodes whose bodies are being analysed, to detect recursion.
    in_progress: Vec<String>,
    out: &'a mut Vec<Diagnostic>,
}

impl Pass<'_> {
    /// Analyses a node on first use, so that callees come before callers.
    fn summary_of(&mut self, name: &str) -> Option<Summary> {
        if let Some(summary) = self.summaries.get(name) {
            return summary.clone();
        }
        let node = *self.nodes.get(name)?;
        self.in_progress.push(name.to_owned());

        let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut defined_at: BTreeMap<String, Span> = BTreeMap::new();
        let mut recursive = false;
        for item in &node.body {
            let ast::Item::Equation(equation) = item else {
                continue;
            };
            let Some(mut needs) = self.needs(&equation.rhs) else {
                recursive = true;
                continue;
            };
            // `A[i] = ... A[i - 1] ...` reads an element defined before.
            if let ([target], false) = (equation.lhs.as_slice(), equation.indices.is_empty())
                && earlier_only(&equation.rhs, &target.name, &equation.indices)
            {
                for component in &mut needs {
                    component.remove(&target.name);
                }
            }
            for (index, target) in equation.lhs.iter().enumerate() {
                // If the shapes do not match, the typechecker has complained;
                // assume that every target needs everything.
                let needed = if needs.len() == equation.lhs.len() {
                    needs[index].clone()
                } else {
                    needs.iter().flatten().cloned().collect()
                };
                edges.entry(target.name.clone()).or_default().extend(needed);
                defined_at.entry(target.name.clone()).or_insert(target.span);
            }
        }
        // A bound of a subrange defines nothing, but may call a node.
        for bound in node.bounds() {
            if self.needs(bound).is_none() {
                recursive = true;
            }
        }
        // Nor does a contract, except its ghosts. A ghost cannot need itself.
        // A contract is analysed as the node that stands for it.
        if let Some(contract) = node
            .contract
            .as_ref()
            .filter(|_| contract::is_contract(name))
        {
            let mut parts = Vec::new();
            contract.for_each_expr(&mut |expr| parts.push(expr));
            for part in parts {
                if let ExprKind::Call { .. } = part.kind
                    && self.needs(part).is_none()
                {
                    recursive = true;
                }
            }
            for ghost in contract.ghosts() {
                let Some(needs) = self.needs(&ghost.value) else {
                    recursive = true;
                    continue;
                };
                edges
                    .entry(ghost.name.name.clone())
                    .or_default()
                    .extend(needs.into_iter().flatten());
                defined_at
                    .entry(ghost.name.name.clone())
                    .or_insert(ghost.name.span);
            }
        }
        self.in_progress.pop();

        let summary = if recursive {
            None
        } else {
            self.report_cycles(&edges, &defined_at);
            // As in Kind 2, every output of an imported node needs every
            // input: its body, which would say otherwise, is unknown.
            if node.imported {
                return self.summarised(
                    name,
                    Some(vec![(0..node.inputs.len()).collect(); node.outputs.len()]),
                );
            }
            Some(
                node.outputs
                    .iter()
                    .map(|output| {
                        let reached = reachable(&edges, &output.name.name);
                        node.inputs
                            .iter()
                            .enumerate()
                            .filter(|(_, input)| reached.contains(&input.name.name))
                            .map(|(index, _)| index)
                            .collect()
                    })
                    .collect(),
            )
        };
        self.summarised(name, summary)
    }

    fn summarised(&mut self, name: &str, summary: Option<Summary>) -> Option<Summary> {
        self.summaries.insert(name.to_owned(), summary.clone());
        summary
    }

    /// `None` if the expression calls a node that is part of a recursion.
    fn needs(&mut self, expr: &ast::Expr) -> Option<Needs> {
        let merged =
            |parts: Vec<Needs>| -> Needs { vec![parts.into_iter().flatten().flatten().collect()] };
        Some(match &expr.kind {
            ExprKind::Bool(_)
            | ExprKind::Int(_)
            | ExprKind::Real(_)
            | ExprKind::ModeRef(_)
            | ExprKind::Error
            | ExprKind::Any { .. }
            | ExprKind::Ascription { .. } => {
                vec![BTreeSet::new()]
            }
            ExprKind::Name(name) => vec![BTreeSet::from([name.clone()])],
            ExprKind::Tuple(elements) => {
                let mut all = Vec::new();
                for element in elements {
                    all.extend(self.needs(element)?);
                }
                all
            }
            ExprKind::Array(elements) | ExprKind::TupleValue(elements) => {
                let mut parts = Vec::new();
                for element in elements {
                    parts.push(self.needs(element)?);
                }
                merged(parts)
            }
            // Not the name of a field that it changes.
            ExprKind::Update { value, assignments } => {
                let mut parts = vec![self.needs(value)?];
                for part in assignments.iter().flat_map(ast::Assignment::exprs) {
                    parts.push(self.needs(part)?);
                }
                merged(parts)
            }
            ExprKind::Index { array: a, index: b } | ExprKind::Repeat { value: a, count: b } => {
                merged(vec![self.needs(a)?, self.needs(b)?])
            }
            ExprKind::Field { record, .. } => merged(vec![self.needs(record)?]),
            ExprKind::Record { fields, .. } => {
                let mut parts = Vec::new();
                for (_, value) in fields {
                    parts.push(self.needs(value)?);
                }
                merged(parts)
            }
            // The value of the previous step is known already.
            ExprKind::Unary {
                op: UnaryOp::Pre,
                operand,
                ..
            } => vec![BTreeSet::new(); self.needs(operand)?.len()],
            ExprKind::Unary { operand, .. } => self.needs(operand)?,
            // `a fby b` is `a -> pre b`: only `a` is needed now.
            ExprKind::Binary {
                op: BinaryOp::Fby,
                lhs,
                rhs,
                ..
            } => {
                self.needs(rhs)?;
                self.needs(lhs)?
            }
            ExprKind::Binary {
                op: BinaryOp::Arrow,
                lhs,
                rhs,
                ..
            } => pairwise(self.needs(lhs)?, self.needs(rhs)?),
            ExprKind::Binary { lhs, rhs, .. } => merged(vec![self.needs(lhs)?, self.needs(rhs)?]),
            ExprKind::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => {
                let condition: BTreeSet<String> =
                    self.needs(condition)?.into_iter().flatten().collect();
                let mut branches = pairwise(self.needs(then_branch)?, self.needs(else_branch)?);
                for component in &mut branches {
                    component.extend(condition.iter().cloned());
                }
                branches
            }
            ExprKind::When { expr, clock } => {
                let mut needed = self.needs(expr)?;
                for component in &mut needed {
                    component.insert(clock.name.name.clone());
                }
                needed
            }
            ExprKind::Merge { on, cases } => {
                let mut needed: Option<Vec<BTreeSet<String>>> = None;
                for case in cases {
                    let case = self.needs(&case.expr)?;
                    needed = Some(match needed {
                        None => case,
                        Some(before) => pairwise(before, case),
                    });
                }
                let mut needed = needed.unwrap_or_else(|| vec![BTreeSet::new()]);
                for component in &mut needed {
                    component.insert(on.name.clone());
                }
                needed
            }
            ExprKind::Call {
                callee,
                args,
                clock: Some(clock),
            } => {
                // The outputs need what the call needs, and the clocking: in a
                // step of the node, its outputs are its own; elsewhere they
                // are the defaults or the last ones.
                let plain = ast::Expr {
                    kind: ExprKind::Call {
                        callee: callee.clone(),
                        args: args.clone(),
                        clock: None,
                    },
                    span: Span::new(0, 0),
                };
                let mut needed = self.needs(&plain)?;
                let mut clocking = BTreeSet::new();
                for condition in clock.every.iter().chain(&clock.restart) {
                    clocking.extend(self.needs(condition)?.into_iter().flatten());
                }
                for (at, component) in needed.iter_mut().enumerate() {
                    component.extend(clocking.iter().cloned());
                    if let Some(default) = clock.defaults.as_ref().and_then(|d| d.get(at)) {
                        component.extend(self.needs(default)?.into_iter().flatten());
                    }
                }
                needed
            }
            ExprKind::Call {
                callee,
                args,
                clock: None,
            } => {
                let mut arguments = Vec::new();
                for arg in args {
                    let needed: BTreeSet<String> = self.needs(arg)?.into_iter().flatten().collect();
                    arguments.push(needed);
                }
                if self.in_progress.contains(&callee.name) {
                    self.report_recursion(callee);
                    return None;
                }
                match self.summary_of(&callee.name) {
                    Some(summary) => summary
                        .iter()
                        .map(|inputs| {
                            inputs
                                .iter()
                                .filter_map(|index| arguments.get(*index))
                                .flatten()
                                .cloned()
                                .collect()
                        })
                        .collect(),
                    None if self.nodes.contains_key(callee.name.as_str()) => return None,
                    // An unknown node: the typechecker has complained. Assume
                    // that every output needs every argument.
                    None => {
                        let outputs = self
                            .symbols
                            .nodes
                            .get(&callee.name)
                            .map_or(1, |signature| signature.outputs.len());
                        vec![arguments.into_iter().flatten().collect(); outputs.max(1)]
                    }
                }
            }
        })
    }

    fn report_recursion(&mut self, callee: &ast::Ident) {
        let start = self
            .in_progress
            .iter()
            .position(|name| name == &callee.name)
            .unwrap_or(0);
        let mut chain: Vec<&str> = self.in_progress[start..]
            .iter()
            .map(String::as_str)
            .collect();
        chain.push(&callee.name);
        let message = if chain.len() == 2 {
            format!("node `{}` calls itself", callee.name)
        } else {
            format!("node `{}` calls itself through other nodes", callee.name)
        };
        self.out.push(
            Diagnostic::error(codes::RECURSION, message, callee.span)
                .label("this call closes the cycle")
                .note(format!("the chain of calls is {}", chain.join(" -> ")))
                .note("every call is a separate copy of the node, so a node cannot contain itself"),
        );
    }

    fn report_cycles(
        &mut self,
        edges: &BTreeMap<String, BTreeSet<String>>,
        defined_at: &BTreeMap<String, Span>,
    ) {
        let mut reported: BTreeSet<BTreeSet<String>> = BTreeSet::new();
        for start in edges.keys() {
            let Some(cycle) = cycle_through(edges, start) else {
                continue;
            };
            if !reported.insert(cycle.iter().cloned().collect()) {
                continue;
            }
            let message = match cycle.as_slice() {
                [only] => format!("`{only}` needs its own value in the same step"),
                _ => format!(
                    "`{}` needs its own value in the same step, through {}",
                    cycle[0],
                    cycle[1..]
                        .iter()
                        .map(|name| format!("`{name}`"))
                        .collect::<Vec<_>>()
                        .join(" and ")
                ),
            };
            let span_of = |name: &String| defined_at.get(name).copied().unwrap_or(Span::new(0, 0));
            let next = |index: usize| &cycle[(index + 1) % cycle.len()];
            let mut diagnostic =
                Diagnostic::error(codes::CAUSALITY_CYCLE, message, span_of(&cycle[0]))
                    .label(format!("`{}` needs `{}`", cycle[0], next(0)));
            for (index, name) in cycle.iter().enumerate().skip(1) {
                diagnostic = diagnostic
                    .secondary(span_of(name), format!("`{name}` needs `{}`", next(index)));
            }
            self.out
                .push(diagnostic.help(
                    "break the cycle with `pre`, which reads the value of the previous step",
                ));
        }
    }
}

/// Combines two values component by component. Shapes that differ are a type
/// error; everything is merged into one component then.
fn pairwise(left: Needs, right: Needs) -> Needs {
    if left.len() == right.len() {
        left.into_iter()
            .zip(right)
            .map(|(mut a, b)| {
                a.extend(b);
                a
            })
            .collect()
    } else {
        vec![left.into_iter().chain(right).flatten().collect()]
    }
}

/// Everything that `start` needs, directly or through other variables.
fn reachable(edges: &BTreeMap<String, BTreeSet<String>>, start: &str) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut stack = vec![start.to_owned()];
    while let Some(name) = stack.pop() {
        for needed in edges.get(&name).into_iter().flatten() {
            if seen.insert(needed.clone()) {
                stack.push(needed.clone());
            }
        }
    }
    seen
}

/// A shortest chain `start -> ... -> start`, without the closing `start`.
fn cycle_through(edges: &BTreeMap<String, BTreeSet<String>>, start: &str) -> Option<Vec<String>> {
    let mut came_from: BTreeMap<String, String> = BTreeMap::new();
    let mut queue = std::collections::VecDeque::from([start.to_owned()]);
    while let Some(name) = queue.pop_front() {
        for needed in edges.get(&name).into_iter().flatten() {
            if needed == start {
                let mut chain = vec![name.clone()];
                while let Some(previous) = came_from.get(chain.last()?) {
                    chain.push(previous.clone());
                }
                chain.reverse();
                return Some(chain);
            }
            if !came_from.contains_key(needed) && needed != start {
                came_from.insert(needed.clone(), name.clone());
                queue.push_back(needed.clone());
            }
        }
    }
    None
}

/// Whether `expr`, the definition of every element of `array` with the
/// indices `indices`, reads `array` within the step only at elements that
/// come before: `array[i - 1]`, or `array[i][j - 2]`.
fn earlier_only(expr: &ast::Expr, array: &str, indices: &[ast::Ident]) -> bool {
    match &expr.kind {
        // The previous step is known already.
        ExprKind::Unary {
            op: UnaryOp::Pre, ..
        } => true,
        ExprKind::Binary {
            op: BinaryOp::Fby,
            lhs,
            ..
        } => earlier_only(lhs, array, indices),
        ExprKind::Name(name) => name != array,
        ExprKind::Index { .. } => {
            // `array[e1][e2]...`: the chain of indices, outermost last.
            let mut chain = Vec::new();
            let mut current = expr;
            while let ExprKind::Index {
                array: inner,
                index,
            } = &current.kind
            {
                chain.push(index.as_ref());
                current = inner;
            }
            chain.reverse();
            match &current.kind {
                ExprKind::Name(name) if name == array => {
                    before(&chain, indices)
                        && chain
                            .iter()
                            .all(|index| earlier_only(index, array, indices))
                }
                _ => {
                    earlier_only(current, array, indices)
                        && chain
                            .iter()
                            .all(|index| earlier_only(index, array, indices))
                }
            }
        }
        _ => expr
            .children()
            .into_iter()
            .all(|part| earlier_only(part, array, indices)),
    }
}

/// Whether the element at `chain` comes before the element being defined:
/// the same index up to one position, which is the index minus a positive
/// number.
fn before(chain: &[&ast::Expr], indices: &[ast::Ident]) -> bool {
    for (at, index) in chain.iter().enumerate() {
        let Some(own) = indices.get(at) else {
            return false;
        };
        match &index.kind {
            ExprKind::Name(name) if *name == own.name => continue,
            ExprKind::Binary {
                op: BinaryOp::Sub,
                lhs,
                rhs,
                ..
            } => {
                let same = matches!(&lhs.kind, ExprKind::Name(name) if *name == own.name);
                let positive = matches!(&rhs.kind, ExprKind::Int(text) if text.parse::<u64>().is_ok_and(|n| n > 0));
                return same && positive;
            }
            _ => return false,
        }
    }
    false
}
