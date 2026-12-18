//! Runs a node step by step and records what it computes.
//!
//! Everything here is typed: inputs go in as [`Value`]s, and a run comes back
//! as a [`Trace`] of values. Reading and writing them as text, such as CSV, is
//! the job of [`crate::text`].

use std::collections::BTreeMap;

use lustre_parser::ast;

use crate::interp::{SimError, Simulator};
use crate::prove::Kind;
use crate::types::Type;
use crate::value::Value;
use crate::{Analysis, Span};

/// What a variable is to the node it belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Input,
    Output,
    Local,
}

/// One variable of a trace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    pub name: String,
    pub ty: Type,
    pub role: Role,
}

/// The values of some variables of a node, step by step.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trace {
    pub columns: Vec<Column>,
    /// One entry per step, counted from 0; within it, one value per column.
    pub steps: Vec<Vec<Value>>,
}

impl Trace {
    pub fn len(&self) -> usize {
        self.steps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// The value of the variable `name` in step `step`.
    pub fn value(&self, step: usize, name: &str) -> Option<&Value> {
        let column = self.columns.iter().position(|column| column.name == name)?;
        self.steps.get(step)?.get(column)
    }

    /// The values of the inputs, step by step, in the order of the columns.
    pub fn inputs(&self) -> Vec<Vec<Value>> {
        let inputs: Vec<usize> = (0..self.columns.len())
            .filter(|index| self.columns[*index].role == Role::Input)
            .collect();
        self.steps
            .iter()
            .map(|values| inputs.iter().map(|index| values[*index].clone()).collect())
            .collect()
    }
}

/// What became of one property during a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PropertyResult {
    pub span: Span,
    /// The name the property is given in the source, if any.
    pub name: Option<String>,
    pub kind: Kind,
    /// The first step in which the property was false, counted from 0. A
    /// reachability property is never violated.
    pub violated_at: Option<usize>,
    /// For a reachability property: the first step in which what it looks
    /// for was true, among the steps it looks in.
    pub reached_at: Option<usize>,
    /// The first step in which the property had no value.
    pub undefined_at: Option<usize>,
}

/// An assumption about the inputs that a run broke: an `assert`, or the
/// subrange of an input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailedAssertion {
    pub span: Span,
    /// For a subrange: `x in [0, 10]`. For an assumption of the contract: its
    /// name, if it has one.
    pub name: Option<String>,
    /// Whether it is an assumption of the node's contract.
    pub contract: bool,
    /// The first step in which it was false.
    pub step: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// The inputs, the outputs and the local variables of the node.
    pub trace: Trace,
    pub properties: Vec<PropertyResult>,
    /// The assertions that were false, with the first step in which they were.
    pub failed_assertions: Vec<FailedAssertion>,
}

/// The name of the property at `span`, if it has one. The subrange of a
/// variable is checked at the variable's name: `y in [0, 3]`.
fn property_name(analysis: &Analysis, node: &str, span: Span) -> Option<String> {
    let written = analysis
        .program
        .nodes()
        .flat_map(|node| &node.body)
        .find_map(|item| match item {
            ast::Item::Property(property) if property.span == span => property.name.clone(),
            _ => None,
        });
    written
        .or_else(|| contract_condition(analysis, span).and_then(|(_, name)| name))
        .or_else(|| range_name(analysis, node, span, false))
        .or_else(|| refinement_at(analysis, node, span))
}

/// What the property at `span` is: written in the body, an item of a
/// contract, or the subrange of a variable.
fn property_kind(analysis: &Analysis, span: Span) -> Kind {
    let written = analysis
        .program
        .nodes()
        .flat_map(|node| &node.body)
        .find_map(|item| match item {
            ast::Item::Property(property) if property.span == span => Some(property.kind),
            _ => None,
        });
    match written {
        Some(ast::PropertyKind::Invariant) => return Kind::Property,
        Some(ast::PropertyKind::Reachable(bound)) => {
            let (first, last) = bound.map_or((0, None), |bound| (bound.first, bound.last));
            return Kind::Reachable { first, last };
        }
        Some(ast::PropertyKind::Guard) => return Kind::Guard,
        None => {}
    }
    let contract_items = analysis
        .contracts
        .nodes
        .values()
        .filter_map(|node| node.contract.as_ref())
        .flat_map(|contract| &contract.items);
    for item in contract_items {
        match item {
            ast::ContractItem::Guarantee(condition) if condition.span == span => {
                return Kind::Guarantee;
            }
            ast::ContractItem::Mode(mode)
                if mode.ensures.iter().any(|ensure| ensure.span == span) =>
            {
                return Kind::Ensure {
                    mode: mode.name.name.clone(),
                };
            }
            _ => {}
        }
    }
    let refined = analysis
        .program
        .nodes()
        .flat_map(|node| &node.constraints)
        .chain(&analysis.program.constraints)
        .any(|constraint| constraint.variable.span == span);
    let ranged = analysis.program.nodes().any(|node| {
        node.outputs.iter().chain(&node.locals).any(|decl| {
            decl.name.span == span
                && analysis
                    .symbols
                    .variables
                    .get(&node.name.name)
                    .and_then(|variables| variables.get(&decl.name.name))
                    .is_some_and(Type::has_range)
        })
    });
    if refined && !ranged {
        Kind::Refinement
    } else {
        Kind::Subrange
    }
}

/// What a refinement type requires of the variable of `node`, or the global
/// constant, named at `span`: `x: Pos`.
fn refinement_at(analysis: &Analysis, node: &str, span: Span) -> Option<String> {
    if let Some(constraint) = analysis
        .program
        .constraints
        .iter()
        .find(|constraint| constraint.variable.span == span)
    {
        return Some(format!("constant {}", constraint.variable.name));
    }
    let root = analysis
        .program
        .nodes()
        .find(|each| each.name.name == node)?;
    let constraint = root
        .constraints
        .iter()
        .find(|constraint| constraint.variable.span == span)?;
    Some(crate::refine::name(analysis, root, &constraint.variable))
}

/// The item of a contract at `span`, a condition or an `ensure`: whether it
/// is an assumption, and its name.
fn contract_condition(analysis: &Analysis, span: Span) -> Option<(bool, Option<String>)> {
    analysis
        .contracts
        .nodes
        .values()
        .filter_map(|node| node.contract.as_ref())
        .flat_map(|contract| &contract.items)
        .find_map(|item| match item {
            ast::ContractItem::Assume(condition) if condition.span == span => {
                Some((true, condition.name.clone()))
            }
            ast::ContractItem::Guarantee(condition) if condition.span == span => {
                Some((false, condition.name.clone()))
            }
            ast::ContractItem::Mode(mode) => mode
                .ensures
                .iter()
                .find(|ensure| ensure.span == span)
                .map(|ensure| (false, ensure.name.clone())),
            _ => None,
        })
}

/// `x in [0, 3]` for the variable of `node` named at `span`: an input if
/// `input`, else an output or a local variable.
fn range_name(analysis: &Analysis, node: &str, span: Span, input: bool) -> Option<String> {
    let root = analysis
        .program
        .nodes()
        .find(|each| each.name.name == node)?;
    let mut decls: Box<dyn Iterator<Item = &ast::VarDecl>> = if input {
        Box::new(root.inputs.iter())
    } else {
        Box::new(root.outputs.iter().chain(&root.locals))
    };
    let decl = decls.find(|decl| decl.name.span == span)?;
    let ty = analysis.symbols.variables.get(node)?.get(&decl.name.name)?;
    ty.has_range()
        .then(|| format!("{} in {}", decl.name.name, ty.range_text()))
}

/// Runs `node` on `inputs`: one entry per step, with one value per input in
/// the order in which the node declares them. `constants` gives a value to
/// each constant that the program declares without one.
///
/// The run has as many steps as `inputs` has entries, or `steps` if that is
/// given. A node without inputs has no entries to count, so `steps` is
/// required for it; a simulator that silently runs zero steps shows empty
/// outputs for a working node.
pub fn simulate(
    analysis: &Analysis,
    node: &str,
    inputs: &[Vec<Value>],
    steps: Option<usize>,
    constants: &BTreeMap<String, Value>,
) -> Result<Run, SimError> {
    let message = |text: String| SimError {
        message: text,
        span: None,
    };
    let signature = analysis
        .symbols
        .nodes
        .get(node)
        .ok_or_else(|| message(format!("the program has no node `{node}`")))?;

    let steps = match (steps, signature.inputs.is_empty()) {
        (Some(steps), true) => steps,
        (Some(steps), false) if steps <= inputs.len() => steps,
        (Some(steps), false) => {
            return Err(message(format!(
                "{steps} steps were asked for, and there are inputs for {}",
                inputs.len()
            )));
        }
        (None, false) => inputs.len(),
        (None, true) => {
            return Err(message(format!(
                "node `{node}` has no inputs, so the number of steps must be given"
            )));
        }
    };

    for (name, value) in constants {
        let ty = analysis
            .symbols
            .constants
            .get(name)
            .ok_or_else(|| message(format!("the program has no global constant `{name}`")))?;
        if !value.fits(ty) {
            return Err(message(format!(
                "constant `{name}` is `{ty}`, and `{value}` is not"
            )));
        }
    }

    let mut simulator = Simulator::new(analysis, node, constants)?;
    // The local variables, in declaration order, with their types.
    let declared = analysis
        .program
        .nodes()
        .find(|candidate| candidate.name.name == node);
    let types = analysis.symbols.variables.get(node);
    let locals: Vec<(String, Type)> = declared
        .map(|declared| {
            declared
                .locals
                .iter()
                .map(|local| {
                    let name = local.name.name.clone();
                    let ty = types
                        .and_then(|types| types.get(&name))
                        .cloned()
                        .unwrap_or(Type::Error);
                    (name, ty)
                })
                .collect()
        })
        .unwrap_or_default();
    let column = |(name, ty): &(String, Type), role| Column {
        name: name.clone(),
        ty: ty.clone(),
        role,
    };
    let mut trace = Trace {
        columns: signature
            .inputs
            .iter()
            .map(|input| column(input, Role::Input))
            .chain(
                signature
                    .outputs
                    .iter()
                    .map(|output| column(output, Role::Output)),
            )
            .chain(locals.iter().map(|local| column(local, Role::Local)))
            .collect(),
        steps: Vec::new(),
    };
    let mut properties: Vec<PropertyResult> = Vec::new();
    let mut failed_assertions: Vec<FailedAssertion> = Vec::new();

    // A node without inputs gets an empty set of values in every step.
    let none = Vec::new();
    for step in 0..steps {
        let values = inputs.get(step).unwrap_or(&none);
        if values.len() != signature.inputs.len() {
            return Err(message(format!(
                "step {step}: {} values for {} inputs",
                values.len(),
                signature.inputs.len()
            )));
        }
        for (index, ((name, ty), value)) in signature.inputs.iter().zip(values).enumerate() {
            if !value.fits(ty) {
                return Err(message(format!(
                    "step {step}: input `{name}` is `{ty}`, and `{value}` is not"
                )));
            }
            if signature.constant_inputs[index] && step > 0 && *value != inputs[0][index] {
                return Err(message(format!(
                    "step {step}: input `{name}` is declared `const`, and its value changes"
                )));
            }
        }
        let result = simulator.step(values).map_err(|mut error| {
            error.message = format!("step {step}: {}", error.message);
            error
        })?;

        trace.steps.push(
            values
                .iter()
                .cloned()
                .chain(result.outputs)
                .chain(result.locals)
                .collect(),
        );
        for (index, (span, value)) in result.properties.into_iter().enumerate() {
            if properties.len() <= index {
                properties.push(PropertyResult {
                    span,
                    kind: property_kind(analysis, span),
                    name: property_name(analysis, node, span),
                    violated_at: None,
                    reached_at: None,
                    undefined_at: None,
                });
            }
            let property = &mut properties[index];
            let looked_in = match property.kind {
                Kind::Reachable { first, last } => {
                    Some(step >= first && last.is_none_or(|last| step <= last))
                }
                Kind::Guard => Some(true),
                _ => None,
            };
            match (value, looked_in) {
                (Value::Bool(true), Some(true)) => {
                    property.reached_at = property.reached_at.or(Some(step));
                }
                (Value::Bool(_), Some(_)) | (Value::Bool(true), None) => {}
                (Value::Bool(false), None) => {
                    property.violated_at = property.violated_at.or(Some(step));
                }
                _ => property.undefined_at = property.undefined_at.or(Some(step)),
            }
        }
        for span in result.failed_assertions {
            if !failed_assertions.iter().any(|seen| seen.span == span) {
                let assumed =
                    contract_condition(analysis, span).filter(|(assumption, _)| *assumption);
                failed_assertions.push(FailedAssertion {
                    span,
                    name: match &assumed {
                        Some((_, name)) => name.clone(),
                        None => range_name(analysis, node, span, true)
                            .or_else(|| refinement_at(analysis, node, span)),
                    },
                    contract: assumed.is_some(),
                    step,
                });
            }
        }
    }

    Ok(Run {
        trace,
        properties,
        failed_assertions,
    })
}

/// The nodes that no other node calls, in source order.
pub fn root_nodes(analysis: &Analysis) -> Vec<String> {
    let mut called = Vec::new();
    analysis.program.for_each_expr(&mut |expr| {
        if let lustre_parser::ast::ExprKind::Call { callee, .. } = &expr.kind {
            called.push(callee.name.as_str());
        }
    });
    analysis
        .program
        .nodes()
        .map(|node| node.name.name.clone())
        .filter(|name| !called.contains(&name.as_str()))
        .collect()
}

/// The nodes marked as main, in source order.
pub fn main_nodes(analysis: &Analysis) -> Vec<String> {
    analysis
        .program
        .nodes()
        .filter(|node| node.is_main)
        .map(|node| node.name.name.clone())
        .collect()
}

/// The nodes to prove when none is named: the nodes marked as main, or else
/// every node that no other node calls. Kind 2 analyses the same ones.
pub fn nodes_to_prove(analysis: &Analysis) -> Vec<String> {
    match main_nodes(analysis) {
        marked if !marked.is_empty() => marked,
        _ => root_nodes(analysis),
    }
}

/// The node to run when none is named: the one marked as main, or else the one
/// that no other node calls.
pub fn main_node(analysis: &Analysis) -> Result<String, String> {
    let marked: Vec<&str> = analysis
        .program
        .nodes()
        .filter(|node| node.is_main)
        .map(|node| node.name.name.as_str())
        .collect();
    if let [only] = marked.as_slice() {
        return Ok((*only).to_owned());
    }

    let mut called = Vec::new();
    analysis.program.for_each_expr(&mut |expr| {
        if let lustre_parser::ast::ExprKind::Call { callee, .. } = &expr.kind {
            called.push(callee.name.as_str());
        }
    });
    let top: Vec<&str> = analysis
        .program
        .nodes()
        .map(|node| node.name.name.as_str())
        .filter(|name| !called.contains(name))
        .collect();
    match top.as_slice() {
        [only] => Ok((*only).to_owned()),
        [] => Err("the program has no node to run".to_owned()),
        several => Err(format!(
            "the program has several top-level nodes; name one of them: {}",
            several.join(", ")
        )),
    }
}
