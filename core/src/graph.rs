//! The states a node can reach, as state machines to draw, from the prover's
//! encoding of the node.
//!
//! A state is what a run remembers from one step to the next: the value of
//! the operand of every `pre` and `fby`, in the node and in every call, with
//! the inputs declared `const` and the constants that the program declares
//! without a value. The encoder gives the step over that state: at position 0
//! in [`Mode::Arbitrary`], `pre e` is a free constant, the value remembered,
//! and `e` is the value to remember next. Position 0 in [`Mode::Initial`] is
//! the first step of a run. Properties are left out; they do not change what
//! a run does.
//!
//! The solver lists the states as it lists models: first the states that the
//! first step reaches, then for each state found every state that one more
//! step reaches, each time excluding what it found. A transition carries the
//! inputs that take it. With few `bool` and enumeration inputs the solver
//! lists them, and the list is written as a minimal condition; otherwise the
//! solver eliminates every other constant and simplifies what remains.
//!
//! The same runs, seen by each part on its own (the node, and each call),
//! give the nested machines: a part's state is what it remembers itself, and
//! its transitions carry its own inputs.

#[cfg(feature = "report")]
use serde::Serialize;
#[cfg(feature = "typescript")]
use ts_rs::TS;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use lustre_parser::ast;
use num_bigint::BigInt;

use crate::Analysis;
use crate::encode::{Mode, System, Unrolling, index_paths, sort_of};
use crate::machine::{instance_names, lustre_text, shorten};
use crate::prove::ProveError;
use crate::smt::{Satisfiability, Solver, SolverSession, Sort, Term, field_symbol, variant_symbol};
use crate::types::{MachineType, Range, Size, Type};
use crate::value::Value;

/// How far the exploration goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphLimits {
    /// More states would not make a readable picture.
    pub max_states: usize,
    /// Up to this many combinations of `bool` and enumeration inputs, a guard
    /// is found by listing them; beyond, by eliminating the other constants.
    pub max_combinations: usize,
}

impl Default for GraphLimits {
    fn default() -> Self {
        Self {
            max_states: 40,
            max_combinations: 256,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "report", derive(Serialize))]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct StateGraph {
    pub node: String,
    pub states: Vec<GraphState>,
    pub transitions: Vec<Transition>,
    /// Why the graph stops short of every reachable state, if it does.
    pub incomplete: Option<String>,
    /// The same runs seen by the node and by each call on its own: the root
    /// first, then the calls, each after the part that makes it.
    pub parts: Vec<PartGraph>,
}

/// The state machine of one part of a run: the root node without its calls,
/// or one call. Its states are what it remembers itself; its transitions are
/// labelled with its own inputs.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "report", derive(Serialize))]
#[cfg_attr(feature = "typescript", derive(TS))]
#[cfg_attr(feature = "report", serde(rename_all = "camelCase"))]
pub struct PartGraph {
    /// The call, such as `EDGE#1`; empty for the root.
    pub name: String,
    pub node: String,
    /// The part that makes the call, by index; `None` for the root.
    pub caller: Option<usize>,
    /// Empty if it remembers nothing.
    pub states: Vec<GraphState>,
    pub transitions: Vec<Transition>,
    /// Whether one state and the same inputs lead to different states: then
    /// the transitions also depend on what the part's calls remember, which
    /// the guards do not show.
    pub depends_on_calls: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "report", derive(Serialize))]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct GraphState {
    /// What the node remembers in this state.
    pub remembered: Vec<Remembered>,
}

/// One remembered value: `cars = red`, where `cars` is the operand of a
/// `pre` and `red` its value in the step before.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "report", derive(Serialize))]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct Remembered {
    pub name: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "report", derive(Serialize))]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct Transition {
    /// `None` for the first step, from before the run.
    pub from: Option<usize>,
    pub to: usize,
    /// The inputs that take it, such as `button and not stop`; empty if any
    /// input does.
    pub guard: String,
}

/// One value of the state.
struct Component {
    /// Its name in the flat machine: `EDGE#1.X`.
    name: String,
    /// Its name inside its part: `X`.
    local: String,
    /// The part it belongs to; `None` for a constant of the program.
    part: Option<usize>,
    /// Its sort, to read its values.
    sort: Option<Sort>,
    /// Its value after the first step, before a later step, and after it.
    first_after: Term,
    before: Term,
    after: Term,
}

/// An input that a guard speaks of.
struct GuardInput {
    solver: String,
    name: String,
    /// All its values, if it has few: a `bool`, an enumeration or a small
    /// subrange.
    values: Option<Vec<Value>>,
}

/// Explores the states of `node` that runs reach. `explore` and `simplify`
/// are two fresh sessions with the same solver.
pub async fn state_graph<E: SolverSession, G: SolverSession>(
    analysis: &Analysis,
    node: &str,
    explore: E,
    simplify: G,
    limits: &GraphLimits,
) -> Result<StateGraph, ProveError> {
    if analysis.has_errors() {
        return Err(ProveError("the program has errors".to_owned()));
    }
    let system = System::new(analysis, node)?;
    if system.has_clocks() {
        return Err(ProveError(
            "the state graph does not show activated or restarted nodes yet".to_owned(),
        ));
    }
    let instances: Vec<(&str, &ast::Node)> = system.instances().collect();
    let part_names = instance_names(instances.iter().map(|(path, _)| *path));
    let signature = analysis
        .symbols
        .nodes
        .get(node)
        .ok_or_else(|| ProveError(format!("the program has no node `{node}`")))?;

    // The two steps, and the state before and after them.
    let mut first = Unrolling::new(&system, Mode::Initial);
    let mut step = Unrolling::new(&system, Mode::Arbitrary);
    let first_position = first.position(0)?;
    let step_position = step.position(0)?;
    let mut components: Vec<Component> = Vec::new();
    // What a contract remembers is for checking the node, not part of what
    // the node does: its assumptions constrain the steps, nothing more.
    for delayed in system
        .delayed()
        .into_iter()
        .filter(|delayed| !system.in_contract(delayed.instance))
    {
        // Inside an indexed definition, one value per element.
        let elements_of_owner = match delayed.owner {
            None => vec![Vec::new()],
            Some(equation) => {
                let node = instances[delayed.instance].1;
                let ty = analysis
                    .symbols
                    .variables
                    .get(&node.name.name)
                    .and_then(|types| types.get(&equation.lhs[0].name));
                let mut sizes = Vec::new();
                let mut ty = ty;
                for _ in &equation.indices {
                    match ty {
                        Some(Type::Array(element, Size::Known(size))) => {
                            sizes.push(usize::try_from(*size).unwrap_or(0));
                            ty = Some(element);
                        }
                        _ => {
                            return Err(ProveError(
                                "the state includes an array whose size depends on an input; \
                                 the graph can show arrays of a fixed size only"
                                    .to_owned(),
                            ));
                        }
                    }
                }
                index_paths(&sizes)
                    .into_iter()
                    .map(|path| {
                        equation
                            .indices
                            .iter()
                            .zip(path)
                            .map(|(name, at)| (name.name.clone(), at))
                            .collect::<Vec<_>>()
                    })
                    .collect()
            }
        };
        for bound in elements_of_owner {
            let terms: Vec<(String, Term)> = bound
                .iter()
                .map(|(name, at)| (name.clone(), Term::Int(BigInt::from(*at))))
                .collect();
            first.bind(terms.clone());
            step.bind(terms);
            let first_after = first.term(delayed.instance, delayed.operand, 0);
            let before = step.term(delayed.instance, delayed.expr, 0);
            let after = step.term(delayed.instance, delayed.operand, 0);
            let sorts = step.sorts(delayed.instance, delayed.operand);
            first.bind(Vec::new());
            step.bind(Vec::new());
            let (first_after, before, after, sorts) = (first_after?, before?, after?, sorts?);
            let at: Vec<String> = bound
                .iter()
                .map(|(name, at)| format!("{name} = {at}"))
                .collect();
            let at = if at.is_empty() {
                String::new()
            } else {
                format!(" ({})", at.join(", "))
            };
            let span = delayed.operand.span;
            // `pre w[i - 1]` keeps an element of `w`: `w[0]` for `i = 1`. Out
            // of range, it keeps nothing that a run can see.
            let node = instances[delayed.instance].1;
            let text = match element_of(delayed.operand, &bound, analysis, node) {
                Some(Some(element)) => element,
                Some(None) => continue,
                None => format!("{}{at}", shorten(span.text(analysis.sources.text()))),
            };
            let width = after.len();
            let types: Vec<Option<&Type>> = match analysis.symbols.expressions.get(&span) {
                Some(Type::Tuple(types)) => types.iter().map(Some).collect(),
                ty => vec![ty; width],
            };
            for (component, ((((first_after, before), after), sort), ty)) in first_after
                .into_iter()
                .zip(before)
                .zip(after)
                .zip(sorts)
                .zip(types)
                .enumerate()
            {
                let local = if width > 1 {
                    format!("{text}[{component}]")
                } else {
                    text.clone()
                };
                // An array is one value per element.
                for (suffix, sort, terms) in elements(ty, sort, [first_after, before, after])? {
                    let local = format!("{local}{suffix}");
                    let part = &part_names[delayed.instance];
                    let [first_after, before, after] = terms;
                    components.push(Component {
                        name: if part.is_empty() {
                            local.clone()
                        } else {
                            format!("{part}.{local}")
                        },
                        local,
                        part: Some(delayed.instance),
                        sort: Some(sort),
                        first_after,
                        before,
                        after,
                    });
                }
            }
        }
    }
    let root_path = instances[0].0;
    let mut free_inputs: Vec<&str> = Vec::new();
    for ((name, _), constant) in signature.inputs.iter().zip(&signature.constant_inputs) {
        if !constant {
            free_inputs.push(name);
            continue;
        }
        let value = Term::var(format!("{root_path}.{name}@0"));
        let ty = signature
            .inputs
            .iter()
            .find(|(input, _)| input == name)
            .map(|(_, ty)| ty);
        components.push(Component {
            name: name.clone(),
            local: name.clone(),
            part: Some(0),
            sort: ty.and_then(sort_of),
            first_after: value.clone(),
            before: value.clone(),
            after: value,
        });
    }
    let free_constants = system.free_constants();
    for (name, solver_name, sort) in &free_constants {
        let value = Term::var(solver_name.clone());
        components.push(Component {
            name: name.clone(),
            local: name.clone(),
            part: None,
            sort: Some(sort.clone()),
            first_after: value.clone(),
            before: value.clone(),
            after: value,
        });
    }
    let mut first_declarations = first_position.declarations;
    first_declarations.extend(first.take_pending());
    let mut step_declarations = step_position.declarations;
    step_declarations.extend(step.take_pending());

    let mut explorer = Solver::start(explore).await?;
    let mut simplifier = Solver::start(simplify).await?;
    declare_types(&mut explorer, &system).await?;
    declare_types(&mut simplifier, &system).await?;
    for (_, solver_name, sort) in &free_constants {
        explorer.declare(solver_name, sort).await?;
    }

    // The inputs that guards speak of, per part. A record input is split into
    // its fields, each a constant of its own that equals the field: a guard
    // then reads `c.turn and not c.move`.
    let mut first_constraints = first_position.constraints.clone();
    let mut step_constraints = step_position.constraints.clone();
    let mut guard_inputs: Vec<Vec<GuardInput>> = Vec::new();
    for (part, (path, part_node)) in instances.iter().enumerate() {
        let mut inputs = Vec::new();
        for decl in &part_node.inputs {
            let name = &decl.name.name;
            if part == 0 && !free_inputs.contains(&name.as_str()) {
                continue;
            }
            let ty = analysis
                .symbols
                .variables
                .get(&part_node.name.name)
                .and_then(|types| types.get(name));
            let whole = Term::var(format!("{path}.{name}@0"));
            for (suffix, term, ty) in input_fields(whole, ty) {
                let solver = format!("{path}.{name}{suffix}@0");
                if !suffix.is_empty() {
                    let sort = ty.and_then(sort_of).ok_or_else(|| {
                        ProveError(format!("the field `{name}{suffix}` has no sort"))
                    })?;
                    for declarations in [&mut first_declarations, &mut step_declarations] {
                        declarations.push((solver.clone(), sort.clone()));
                    }
                    let definition = Term::var(solver.clone()).eq(term);
                    first_constraints.push(definition.clone());
                    step_constraints.push(definition);
                }
                inputs.push(GuardInput {
                    solver,
                    name: format!("{name}{suffix}"),
                    values: match ty {
                        Some(Type::Bool) => Some(vec![Value::Bool(false), Value::Bool(true)]),
                        // A small subrange: its values, like an enumeration's.
                        Some(Type::Subrange(Range {
                            low: Some(Size::Known(low)),
                            high: Some(Size::Known(high)),
                        })) if high - low < 16 => Some((*low..=*high).map(Value::int).collect()),
                        Some(Type::Enum(enumeration)) => Some(
                            enumeration
                                .variants
                                .iter()
                                .map(|variant| Value::Enum(variant.clone()))
                                .collect(),
                        ),
                        _ => None,
                    },
                });
            }
        }
        guard_inputs.push(inputs);
    }
    for inputs in &guard_inputs {
        for input in inputs {
            let sort = step_declarations
                .iter()
                .find(|(name, _)| *name == input.solver)
                .map(|(_, sort)| sort.clone())
                .ok_or_else(|| ProveError(format!("input `{}` is not declared", input.name)))?;
            simplifier.declare(&input.solver, &sort).await?;
        }
    }

    // The states, breadth first.
    let first_after: Vec<Term> = components.iter().map(|c| c.first_after.clone()).collect();
    let before: Vec<Term> = components.iter().map(|c| c.before.clone()).collect();
    let after: Vec<Term> = components.iter().map(|c| c.after.clone()).collect();
    let mut states: Vec<Vec<Value>> = Vec::new();
    let mut edges: Vec<(Option<usize>, usize)> = Vec::new();
    let mut incomplete = None;
    let mut add = |values: Vec<Value>, states: &mut Vec<Vec<Value>>| {
        if let Some(known) = states.iter().position(|state| *state == values) {
            return Some(known);
        }
        if states.len() >= limits.max_states {
            incomplete = Some(format!(
                "the node has more than {} states",
                limits.max_states
            ));
            return None;
        }
        states.push(values);
        Some(states.len() - 1)
    };

    explorer.push().await?;
    enter(&mut explorer, &first_declarations, &first_constraints).await?;
    let sorts: Vec<Option<Sort>> = components.iter().map(|c| c.sort.clone()).collect();
    for values in models(&mut explorer, &first_after, &sorts, limits.max_states + 1).await? {
        if let Some(to) = add(values, &mut states) {
            edges.push((None, to));
        }
    }
    explorer.pop().await?;

    explorer.push().await?;
    enter(&mut explorer, &step_declarations, &step_constraints).await?;
    let mut next = 0;
    while next < states.len() {
        explorer.push().await?;
        explorer.assert(&equal(&before, &states[next])?).await?;
        let found = models(&mut explorer, &after, &sorts, limits.max_states + 1).await?;
        explorer.pop().await?;
        for values in found {
            if let Some(to) = add(values, &mut states) {
                edges.push((Some(next), to));
            }
        }
        next += 1;
    }
    explorer.pop().await?;

    let variants: Vec<String> = analysis.symbols.variants.keys().cloned().collect();

    // The guards: in the scope of the first step, then of a later one.
    let mut flat_guards: HashMap<(Option<usize>, usize), String> = HashMap::new();
    let projections: Vec<Vec<usize>> = (0..instances.len())
        .map(|part| {
            (0..components.len())
                .filter(|component| components[*component].part == Some(part))
                .collect()
        })
        .collect();
    let mut part_edges: Vec<Vec<(Option<usize>, usize, Guard)>> = vec![Vec::new(); instances.len()];
    let part_states: Vec<Vec<Vec<Value>>> = projections
        .iter()
        .map(|own| {
            let mut seen: Vec<Vec<Value>> = Vec::new();
            for state in &states {
                let projected: Vec<Value> = own.iter().map(|c| state[*c].clone()).collect();
                if !own.is_empty() && !seen.contains(&projected) {
                    seen.push(projected);
                }
            }
            seen
        })
        .collect();
    let project = |part: usize, state: usize| -> usize {
        let projected: Vec<Value> = projections[part]
            .iter()
            .map(|c| states[state][*c].clone())
            .collect();
        part_states[part]
            .iter()
            .position(|known| *known == projected)
            .expect("every state projects to a state of the part")
    };

    for first_step in [true, false] {
        let (declarations, constraints, targets) = if first_step {
            (&first_declarations, &first_constraints, &first_after)
        } else {
            (&step_declarations, &step_constraints, &after)
        };
        explorer.push().await?;
        enter(&mut explorer, declarations, constraints).await?;
        let context = Context {
            declarations,
            variants: &variants,
            constraints,
            free_constants: &free_constants,
            limits,
        };
        for &(from, to) in edges
            .iter()
            .filter(|(from, _)| from.is_none() == first_step)
        {
            let mut condition = vec![equal(targets, &states[to])?];
            if let Some(from) = from {
                condition.push(equal(&before, &states[from])?);
            }
            let found = guard(
                &mut explorer,
                &mut simplifier,
                &context,
                &Term::and(condition),
                &guard_inputs[0],
            )
            .await?;
            flat_guards.insert((from, to), found.text);
        }
        for part in 0..instances.len() {
            if projections[part].is_empty() {
                continue;
            }
            let pairs: BTreeSet<(Option<usize>, usize)> = edges
                .iter()
                .filter(|(from, _)| from.is_none() == first_step)
                .map(|&(from, to)| (from.map(|from| project(part, from)), project(part, to)))
                .collect();
            for (from, to) in pairs {
                let own_targets: Vec<Term> = projections[part]
                    .iter()
                    .map(|c| targets[*c].clone())
                    .collect();
                let mut condition = vec![equal(&own_targets, &part_states[part][to])?];
                if let Some(from) = from {
                    // Any reachable state that the part sees as `from`.
                    let sources = (0..states.len())
                        .filter(|state| project(part, *state) == from)
                        .map(|state| equal(&before, &states[state]))
                        .collect::<Result<Vec<_>, _>>()?;
                    condition.push(Term::or(sources));
                }
                let found = guard(
                    &mut explorer,
                    &mut simplifier,
                    &context,
                    &Term::and(condition),
                    &guard_inputs[part],
                )
                .await?;
                part_edges[part].push((from, to, found));
            }
        }
        explorer.pop().await?;
    }

    // Whether a part goes to different states on the same inputs.
    let mut depends: Vec<bool> = vec![false; instances.len()];
    for (part, found) in part_edges.iter().enumerate() {
        for (index, (from, to, guard)) in found.iter().enumerate() {
            for (other_from, other_to, other) in &found[index + 1..] {
                if from == other_from
                    && to != other_to
                    && overlap(&mut simplifier, guard, other).await?
                {
                    depends[part] = true;
                }
            }
        }
    }

    let flat_states = states
        .iter()
        .map(|values| state_of(components.iter().map(|c| c.name.as_str()), values))
        .collect();
    let transitions = edges
        .iter()
        .map(|&(from, to)| Transition {
            from,
            to,
            guard: flat_guards.remove(&(from, to)).unwrap_or_default(),
        })
        .collect();
    let parts = instances
        .iter()
        .enumerate()
        .map(|(part, (_, part_node))| PartGraph {
            name: part_names[part].clone(),
            node: part_node.name.name.clone(),
            caller: (part > 0).then(|| caller_of(&instances, part)),
            states: part_states[part]
                .iter()
                .map(|values| {
                    let names = projections[part]
                        .iter()
                        .map(|c| components[*c].local.as_str());
                    state_of(names, values)
                })
                .collect(),
            transitions: part_edges[part]
                .iter()
                .map(|(from, to, guard)| Transition {
                    from: *from,
                    to: *to,
                    guard: guard.text.clone(),
                })
                .collect(),
            depends_on_calls: depends[part],
        })
        .collect();

    Ok(StateGraph {
        node: node.to_owned(),
        states: flat_states,
        transitions,
        incomplete,
        parts,
    })
}

/// For `A[e]` with `A` an array of known size and `e` a number once the
/// index variables have their values: `Some(Some("A[2]"))` in range,
/// `Some(None)` out of range, and `None` for any other operand.
fn element_of(
    operand: &ast::Expr,
    bound: &[(String, usize)],
    analysis: &Analysis,
    node: &ast::Node,
) -> Option<Option<String>> {
    let ast::ExprKind::Index { array, index } = &operand.kind else {
        return None;
    };
    let ast::ExprKind::Name(name) = &array.kind else {
        return None;
    };
    let ty = analysis.symbols.variables.get(&node.name.name)?.get(name)?;
    let Type::Array(_, Size::Known(size)) = ty else {
        return None;
    };
    let at = fold(index, bound)?;
    Some((0..*size).contains(&at).then(|| format!("{name}[{at}]")))
}

/// The value of an index made of numbers, index variables, `+` and `-`.
fn fold(expr: &ast::Expr, bound: &[(String, usize)]) -> Option<i64> {
    match &expr.kind {
        ast::ExprKind::Int(text) => text.parse().ok(),
        ast::ExprKind::Name(name) => bound
            .iter()
            .find(|(bound, _)| bound == name)
            .and_then(|(_, at)| i64::try_from(*at).ok()),
        ast::ExprKind::Binary {
            op: ast::BinaryOp::Add,
            lhs,
            rhs,
            ..
        } => fold(lhs, bound)?.checked_add(fold(rhs, bound)?),
        ast::ExprKind::Binary {
            op: ast::BinaryOp::Sub,
            lhs,
            rhs,
            ..
        } => fold(lhs, bound)?.checked_sub(fold(rhs, bound)?),
        _ => None,
    }
}

/// The elements of a remembered value of type `ty`: itself if it is neither
/// an array nor a record, else one entry per element or field, with its index
/// or field (`[2]`, `.x`), its sort and its terms. An array whose size depends on an input has no fixed number of
/// elements, and cannot be drawn.
type Element = (String, Sort, [Term; 3]);

fn elements(ty: Option<&Type>, sort: Sort, terms: [Term; 3]) -> Result<Vec<Element>, ProveError> {
    const MOST: i64 = 32;
    if let Some(Type::Record(record)) = ty {
        let mut found = Vec::new();
        for (field, field_type) in &record.fields {
            let accessor = field_symbol(&record.name, field);
            let read = |term: &Term| Term::Call(accessor.clone(), vec![term.clone()]);
            let inner = [read(&terms[0]), read(&terms[1]), read(&terms[2])];
            let field_sort = sort_of(field_type)
                .ok_or_else(|| ProveError(format!("the field `{field}` has no sort")))?;
            for (suffix, sort, terms) in elements(Some(field_type), field_sort, inner)? {
                found.push((format!("{}{suffix}", part(record, field)), sort, terms));
            }
        }
        return Ok(found);
    }
    let (Some(Type::Array(element, size)), Sort::Array(element_sort)) = (ty, &sort) else {
        return Ok(vec![(String::new(), sort, terms)]);
    };
    let Size::Known(size) = size else {
        return Err(ProveError(format!(
            "the state includes an array of size `{size}`, which depends on an input; \
             the graph can show arrays of a fixed size only"
        )));
    };
    if *size > MOST {
        return Err(ProveError(format!(
            "the state includes an array of {size} elements; the graph shows arrays of \
             at most {MOST}"
        )));
    }
    let mut found = Vec::new();
    for at in 0..(*size).max(0) {
        let select =
            |term: &Term| Term::App("select", vec![term.clone(), Term::Int(BigInt::from(at))]);
        let inner = [select(&terms[0]), select(&terms[1]), select(&terms[2])];
        for (suffix, sort, terms) in elements(Some(element), (**element_sort).clone(), inner)? {
            found.push((format!("[{at}]{suffix}"), sort, terms));
        }
    }
    Ok(found)
}

/// The fields of an input of type `ty` whose value is `term`, down to those
/// that are not records, with their path (`.turn`) and type; the input
/// itself, with an empty path, if it is not a record.
fn input_fields(term: Term, ty: Option<&Type>) -> Vec<(String, Term, Option<&Type>)> {
    let Some(Type::Record(record)) = ty else {
        return vec![(String::new(), term, ty)];
    };
    let mut found = Vec::new();
    for (field, field_type) in &record.fields {
        let read = Term::Call(field_symbol(&record.name, field), vec![term.clone()]);
        for (suffix, term, ty) in input_fields(read, Some(field_type)) {
            found.push((format!("{}{suffix}", part(record, field)), term, ty));
        }
    }
    found
}

/// How a field is read: `.x`, or `[0]` for an element of a tuple.
fn part(record: &crate::types::Record, field: &str) -> String {
    match record.tuple {
        true => format!("[{field}]"),
        false => format!(".{field}"),
    }
}

/// The index of the part that makes the call of part `part`: the instance
/// whose path is the call's path without its last step.
fn caller_of(instances: &[(&str, &ast::Node)], part: usize) -> usize {
    let path = instances[part].0;
    let parent = path.rsplit_once('/').map_or("", |(parent, _)| parent);
    instances
        .iter()
        .position(|(other, _)| *other == parent)
        .unwrap_or(0)
}

/// A state as names and values; a name that occurs twice is shown once.
fn state_of<'a>(names: impl Iterator<Item = &'a str>, values: &[Value]) -> GraphState {
    let mut remembered: Vec<Remembered> = Vec::new();
    for (name, value) in names.zip(values) {
        // An expression, not a name: `(count(go) = 2) = true`.
        let plain = name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '#' | '[' | ']'));
        let name = if plain {
            name.to_owned()
        } else {
            format!("({name})")
        };
        if !remembered.iter().any(|known| known.name == name) {
            remembered.push(Remembered {
                name,
                value: value.to_string(),
            });
        }
    }
    GraphState { remembered }
}

async fn declare_types<S: SolverSession>(
    solver: &mut Solver<S>,
    system: &System<'_>,
) -> Result<(), ProveError> {
    for sort in system.sorts() {
        solver.declare_sort(&sort).await?;
    }
    for enumeration in system.enums() {
        solver
            .declare_enum(&enumeration.name, &enumeration.variants)
            .await?;
    }
    for (record, fields) in system.records() {
        solver.declare_record(&record, &fields).await?;
    }
    Ok(())
}

/// Declares a position and asserts its constraints.
async fn enter<S: SolverSession>(
    solver: &mut Solver<S>,
    declarations: &[(String, Sort)],
    constraints: &[Term],
) -> Result<(), ProveError> {
    for (name, sort) in declarations {
        solver.declare(name, sort).await?;
    }
    for constraint in constraints {
        solver.assert(constraint).await?;
    }
    Ok(())
}

/// `terms` equal to `values`, one by one.
fn equal(terms: &[Term], values: &[Value]) -> Result<Term, ProveError> {
    let equations = terms
        .iter()
        .zip(values)
        .map(|(term, value)| {
            Term::of_value(value)
                .map(|value| term.clone().eq(value))
                .ok_or_else(|| ProveError(format!("the value `{value}` cannot be written back")))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Term::and(equations))
}

/// The different values that `terms` take in the models of what is
/// asserted, at most `most` of them.
async fn models<S: SolverSession>(
    solver: &mut Solver<S>,
    terms: &[Term],
    sorts: &[Option<Sort>],
    most: usize,
) -> Result<Vec<Vec<Value>>, ProveError> {
    let mut found = Vec::new();
    solver.push().await?;
    while found.len() < most {
        match solver.check().await? {
            Satisfiability::Sat => {
                let values = solver.evaluate(terms).await?;
                // A machine integer comes back as bits; its sort gives its sign.
                let values: Vec<Value> = values
                    .into_iter()
                    .zip(sorts)
                    .map(|(value, sort)| match sort {
                        Some(Sort::BitVec(machine)) => value.as_type(&Type::Machine(*machine)),
                        _ => value,
                    })
                    .collect();
                solver.assert(&equal(terms, &values)?.negated()).await?;
                found.push(values);
            }
            Satisfiability::Unsat => break,
            Satisfiability::Unknown => {
                solver.pop().await?;
                return Err(ProveError(
                    "the solver could not decide which states follow".to_owned(),
                ));
            }
        }
    }
    solver.pop().await?;
    Ok(found)
}

/// What a guard is computed in.
struct Context<'c> {
    declarations: &'c [(String, Sort)],
    /// The values of every enumeration, to write them by name.
    variants: &'c [String],
    constraints: &'c [Term],
    free_constants: &'c [(String, String, Sort)],
    limits: &'c GraphLimits,
}

/// A guard as text, and as what it allows: the combinations of inputs, or a
/// formula over them.
#[derive(Clone)]
struct Guard {
    text: String,
    combinations: Option<Vec<Vec<usize>>>,
    formula: Option<Term>,
}

/// The inputs under which `condition` holds, in the step that the solver's
/// scope describes.
async fn guard<E: SolverSession, G: SolverSession>(
    explorer: &mut Solver<E>,
    simplifier: &mut Solver<G>,
    context: &Context<'_>,
    condition: &Term,
    inputs: &[GuardInput],
) -> Result<Guard, ProveError> {
    let names: Vec<&str> = inputs.iter().map(|input| input.name.as_str()).collect();
    let domains: Option<Vec<Vec<Value>>> =
        inputs.iter().map(|input| input.values.clone()).collect();
    let few = domains.as_ref().filter(|domains| {
        domains
            .iter()
            .try_fold(1usize, |all, domain| all.checked_mul(domain.len()))
            .is_some_and(|count| count <= context.limits.max_combinations)
    });
    if let Some(domains) = few {
        // List the combinations, and write them as a minimal condition.
        let terms: Vec<Term> = inputs
            .iter()
            .map(|input| Term::var(input.solver.clone()))
            .collect();
        explorer.push().await?;
        explorer.assert(condition).await?;
        // Only `bool`s and enumerations: values that need no sort to read.
        let sorts = vec![None; terms.len()];
        let found = models(
            explorer,
            &terms,
            &sorts,
            context.limits.max_combinations + 1,
        )
        .await?;
        explorer.pop().await?;
        let combinations: Vec<Vec<usize>> = found
            .iter()
            .map(|values| {
                values
                    .iter()
                    .zip(domains)
                    .map(|(value, domain)| {
                        domain.iter().position(|known| known == value).unwrap_or(0)
                    })
                    .collect()
            })
            .collect();
        let sizes: Vec<usize> = domains.iter().map(Vec::len).collect();
        let cover =
            minimal_cover(&combinations, &sizes).unwrap_or_else(|| cover(&combinations, &sizes));
        let domains: Vec<(Vec<Value>, bool)> = domains
            .iter()
            .map(|domain| (domain.clone(), true))
            .collect();
        let shown = vec![true; inputs.len()];
        return Ok(Guard {
            text: render_guard(&cover, &names, &domains, &shown),
            combinations: Some(combinations),
            formula: None,
        });
    }

    // Eliminate everything but the numeric inputs, and simplify; the inputs
    // with few values, one combination at a time.
    let mut display: HashMap<String, String> = inputs
        .iter()
        .map(|input| (input.solver.clone(), input.name.clone()))
        .collect();
    for variant in context.variants {
        display.insert(variant_symbol(variant), variant.clone());
    }
    let numeric: BTreeSet<&str> = inputs
        .iter()
        .filter(|input| input.values.is_none())
        .map(|input| input.solver.as_str())
        .collect();
    let finite: Vec<&GuardInput> = inputs
        .iter()
        .filter(|input| input.values.is_some())
        .collect();
    let sizes: Vec<usize> = finite
        .iter()
        .map(|input| input.values.as_ref().map_or(0, Vec::len))
        .collect();
    let split = sizes
        .iter()
        .try_fold(1usize, |all, size| all.checked_mul(*size))
        .is_some_and(|count| count <= context.limits.max_combinations);
    let mut bound: Vec<(String, Sort)> = context
        .declarations
        .iter()
        .filter(|(name, _)| !numeric.contains(name.as_str()))
        // Split, the inputs with few values are fixed in each call, and bound.
        .filter(|(name, _)| split || !finite.iter().any(|input| input.solver == *name))
        .cloned()
        .collect();
    bound.extend(
        context
            .free_constants
            .iter()
            .map(|(_, solver_name, sort)| (solver_name.clone(), sort.clone())),
    );
    let mut body = context.constraints.to_vec();
    body.push(condition.clone());

    if !split || finite.is_empty() {
        let formula = simplifier.eliminate(&bound, &Term::and(body)).await?;
        let text = match &formula {
            Some(Term::Bool(true)) => String::new(),
            Some(formula) => lustre_text(&tidy(sign_bits(formula, context)), &display),
            None => UNSIMPLIFIED.to_owned(),
        };
        return Ok(Guard {
            text,
            combinations: None,
            formula,
        });
    }

    // The numeric condition of each combination; combinations with the same
    // condition are written together.
    let mut groups: Vec<(String, Term, Vec<Vec<usize>>)> = Vec::new();
    let mut alternatives: Vec<Term> = Vec::new();
    for combination in Combinations::new(&sizes) {
        let fixed: Vec<Term> = finite
            .iter()
            .zip(&combination)
            .map(|(input, choice)| {
                let value = &input.values.as_ref().expect("a finite input")[*choice];
                Term::of_value(value)
                    .map(|value| Term::var(input.solver.clone()).eq(value))
                    .ok_or_else(|| {
                        ProveError(format!("the value `{value}` cannot be written back"))
                    })
            })
            .collect::<Result<_, _>>()?;
        let mut with = body.clone();
        with.extend(fixed.iter().cloned());
        let Some(formula) = simplifier.eliminate(&bound, &Term::and(with)).await? else {
            return Ok(Guard {
                text: UNSIMPLIFIED.to_owned(),
                combinations: None,
                formula: None,
            });
        };
        if formula == Term::Bool(false) {
            continue;
        }
        let mut alternative = fixed;
        alternative.push(formula.clone());
        alternatives.push(Term::and(alternative));
        let text = match &formula {
            Term::Bool(true) => String::new(),
            formula => lustre_text(&tidy(sign_bits(formula, context)), &display),
        };
        match groups.iter_mut().find(|(known, _, _)| *known == text) {
            Some((_, _, combinations)) => combinations.push(combination),
            None => groups.push((text, formula, vec![combination])),
        }
    }
    let names: Vec<&str> = finite.iter().map(|input| input.name.as_str()).collect();
    let domains: Vec<(Vec<Value>, bool)> = finite
        .iter()
        .map(|input| (input.values.clone().unwrap_or_default(), true))
        .collect();
    let shown = vec![true; finite.len()];
    let several = groups.len() > 1;
    let parts: Vec<String> = groups
        .iter()
        .map(|(numeric, _, combinations)| {
            let cover =
                minimal_cover(combinations, &sizes).unwrap_or_else(|| cover(combinations, &sizes));
            let finite = render_guard(&cover, &names, &domains, &shown);
            let wrap = |text: &str| {
                if text.contains(" or ") {
                    format!("({text})")
                } else {
                    text.to_owned()
                }
            };
            let text = match (finite.is_empty(), numeric.is_empty()) {
                (true, _) => numeric.clone(),
                (false, true) => finite,
                (false, false) => format!("{} and {}", wrap(&finite), wrap(numeric)),
            };
            if several && (text.contains(" and ") || text.contains(" or ")) {
                format!("({text})")
            } else {
                text
            }
        })
        .collect();
    let text = if parts.iter().any(String::is_empty) {
        String::new()
    } else {
        parts.join(" or ")
    };
    Ok(Guard {
        text,
        combinations: None,
        formula: Some(Term::or(alternatives)),
    })
}

/// A solver's formula with each bit vector constant and each conversion from
/// `int` given a sign, so that it reads as the program does: taken from the
/// variable next to it, or from a signed or unsigned operator, and unsigned
/// otherwise.
fn sign_bits(term: &Term, context: &Context<'_>) -> Term {
    let Term::App(op, args) = term else {
        return term.clone();
    };
    let signed = match *op {
        "bvslt" | "bvsle" | "bvsgt" | "bvsge" | "bvsdiv" | "bvsrem" | "bvashr" => Some(true),
        "bvult" | "bvule" | "bvugt" | "bvuge" | "bvudiv" | "bvurem" | "bvlshr" => Some(false),
        _ => None,
    };
    let beside = args.iter().find_map(|arg| match arg {
        Term::Var(name) => context
            .declarations
            .iter()
            .find_map(|(declared, sort)| match sort {
                Sort::BitVec(machine) if declared == name => Some(machine.signed),
                _ => None,
            }),
        _ => None,
    });
    let signed = beside.or(signed).unwrap_or(false);
    let args = args
        .iter()
        .map(|arg| match arg {
            Term::Bits(machine, value) => {
                let machine = MachineType {
                    signed,
                    bits: machine.bits,
                };
                Term::Bits(machine, crate::value::wrap(machine, value))
            }
            Term::Indexed("int2bv", indices, inner) => Term::Indexed(
                if signed { "int" } else { "uint" },
                indices.clone(),
                inner
                    .iter()
                    .map(|inner| sign_bits(inner, context))
                    .collect(),
            ),
            other => sign_bits(other, context),
        })
        .collect();
    Term::App(op, args)
}

/// A bound on an integer: `x <= k` or `x >= k`.
#[derive(Clone, PartialEq)]
enum Bound {
    AtMost(Term, BigInt),
    AtLeast(Term, BigInt),
}

fn bound_of(term: &Term) -> Option<Bound> {
    match term {
        Term::App("<=", args) => match args.as_slice() {
            [x @ Term::Var(_), Term::Int(k)] => Some(Bound::AtMost(x.clone(), k.clone())),
            _ => None,
        },
        Term::App(">=", args) => match args.as_slice() {
            [x @ Term::Var(_), Term::Int(k)] => Some(Bound::AtLeast(x.clone(), k.clone())),
            _ => None,
        },
        Term::App("not", args) => match args.as_slice() {
            [inner] => match bound_of(inner)? {
                Bound::AtMost(x, k) => Some(Bound::AtLeast(x, k + 1)),
                Bound::AtLeast(x, k) => Some(Bound::AtMost(x, k - 1)),
            },
            _ => None,
        },
        _ => None,
    }
}

/// A solver's formula over integers in the form a person writes it:
/// `x <= 1 and x >= 1` is `x = 1`, and `x <= 0 or x >= 2` is `x <> 1`.
fn tidy(term: Term) -> Term {
    let Term::App(op, args) = term else {
        return term;
    };
    let mut args: Vec<Term> = args.into_iter().map(tidy).collect();
    if op == "and" || op == "or" {
        let mut index = 0;
        while index < args.len() {
            let partner = (index + 1..args.len()).find_map(|other| {
                let merged = match (bound_of(&args[index])?, bound_of(&args[other])?) {
                    (Bound::AtMost(x, low), Bound::AtLeast(y, high))
                    | (Bound::AtLeast(y, high), Bound::AtMost(x, low))
                        if x == y =>
                    {
                        if op == "and" && low == high {
                            Some(x.eq(Term::Int(low)))
                        } else if op == "or" && &high - &low == BigInt::from(2) {
                            Some(x.eq(Term::Int(low + 1)).negated())
                        } else {
                            None
                        }
                    }
                    _ => None,
                }?;
                Some((other, merged))
            });
            if let Some((other, merged)) = partner {
                args.remove(other);
                args[index] = merged;
            }
            index += 1;
        }
        if args.len() == 1 {
            return args.remove(0);
        }
    }
    Term::App(op, args)
}

/// What a guard says when the solver's reply could not be read.
const UNSIMPLIFIED: &str = "(a condition the solver did not simplify)";

/// Whether two guards allow some input in common.
async fn overlap<G: SolverSession>(
    simplifier: &mut Solver<G>,
    a: &Guard,
    b: &Guard,
) -> Result<bool, ProveError> {
    if let (Some(a), Some(b)) = (&a.combinations, &b.combinations) {
        return Ok(a.iter().any(|combination| b.contains(combination)));
    }
    let (Some(a), Some(b)) = (&a.formula, &b.formula) else {
        return Ok(false);
    };
    simplifier.push().await?;
    simplifier
        .assert(&Term::and(vec![a.clone(), b.clone()]))
        .await?;
    let result = simplifier.check().await?;
    simplifier.pop().await?;
    Ok(result == Satisfiability::Sat)
}

/// Every combination of one value per input, as indices into the domains.
struct Combinations {
    sizes: Vec<usize>,
    next: Option<Vec<usize>>,
}

impl Combinations {
    fn new(sizes: &[usize]) -> Self {
        let empty = sizes.contains(&0);
        Self {
            sizes: sizes.to_vec(),
            next: (!empty).then(|| vec![0; sizes.len()]),
        }
    }
}

impl Iterator for Combinations {
    type Item = Vec<usize>;

    fn next(&mut self) -> Option<Vec<usize>> {
        let current = self.next.take()?;
        let mut following = current.clone();
        for position in (0..following.len()).rev() {
            following[position] += 1;
            if following[position] < self.sizes[position] {
                self.next = Some(following);
                return Some(current);
            }
            following[position] = 0;
        }
        Some(current)
    }
}

/// A set of combinations as a disjunction of conjunctions: each conjunction
/// allows, per input, a set of values; an input it leaves out may take any.
type Cover = Vec<BTreeMap<usize, BTreeSet<usize>>>;

/// The fewest conjunctions that allow exactly `combinations`: the prime
/// conjunctions, chosen greedily. `None` if there are too many candidates to
/// try; [`cover`] is then the fallback.
fn minimal_cover(combinations: &[Vec<usize>], sizes: &[usize]) -> Option<Cover> {
    const MOST_CANDIDATES: usize = 20_000;
    if sizes.iter().any(|size| *size > 16) {
        return None;
    }
    let candidates = sizes
        .iter()
        .try_fold(1usize, |all, size| all.checked_mul((1usize << size) - 1))?;
    if candidates > MOST_CANDIDATES {
        return None;
    }
    let allowed: BTreeSet<&Vec<usize>> = combinations.iter().collect();

    // A candidate allows, per input, a non-empty set of values, as a bit mask.
    let inside = |masks: &[usize]| {
        let choices: Vec<Vec<usize>> = masks
            .iter()
            .map(|mask| {
                (0..usize::BITS as usize)
                    .filter(|bit| mask & (1 << bit) != 0)
                    .collect()
            })
            .collect();
        let sizes: Vec<usize> = choices.iter().map(Vec::len).collect();
        Combinations::new(&sizes)
            .map(|picks| {
                picks
                    .iter()
                    .zip(&choices)
                    .map(|(pick, values)| values[*pick])
                    .collect::<Vec<usize>>()
            })
            .collect::<Vec<_>>()
    };
    let mut fitting: Vec<(Vec<usize>, Vec<Vec<usize>>)> = Vec::new();
    let mask_sizes: Vec<usize> = sizes.iter().map(|size| (1 << size) - 1).collect();
    for picks in Combinations::new(&mask_sizes) {
        let masks: Vec<usize> = picks.iter().map(|pick| pick + 1).collect();
        let members = inside(&masks);
        if members.iter().all(|member| allowed.contains(member)) {
            fitting.push((masks, members));
        }
    }
    // Prime: no other fitting candidate allows more.
    let wider = |a: &[usize], b: &[usize]| a != b && a.iter().zip(b).all(|(a, b)| a & b == *b);
    let primes: Vec<&(Vec<usize>, Vec<Vec<usize>>)> = fitting
        .iter()
        .filter(|(masks, _)| !fitting.iter().any(|(other, _)| wider(other, masks)))
        .collect();

    let mut uncovered: BTreeSet<&Vec<usize>> = allowed.clone();
    let mut chosen: Cover = Vec::new();
    while !uncovered.is_empty() {
        // The prime that covers the most of the rest, then the one with the
        // fewest conditions.
        let conditions = |masks: &[usize]| {
            masks
                .iter()
                .zip(sizes)
                .filter(|(mask, size)| **mask != (1 << **size) - 1)
                .count()
        };
        let (masks, members) = primes.iter().max_by_key(|(masks, members)| {
            let gain = members
                .iter()
                .filter(|member| uncovered.contains(member))
                .count();
            (gain, std::cmp::Reverse(conditions(masks)))
        })?;
        for member in members {
            uncovered.remove(member);
        }
        chosen.push(
            masks
                .iter()
                .zip(sizes)
                .enumerate()
                .filter(|(_, (mask, size))| **mask != (1 << **size) - 1)
                .map(|(input, (mask, _))| {
                    let values = (0..usize::BITS as usize).filter(|bit| mask & (1 << bit) != 0);
                    (input, values.collect())
                })
                .collect(),
        );
    }
    Some(chosen)
}

fn cover(combinations: &[Vec<usize>], sizes: &[usize]) -> Cover {
    if combinations.is_empty() {
        return Vec::new();
    }
    let projections: Vec<BTreeSet<usize>> = (0..sizes.len())
        .map(|input| combinations.iter().map(|each| each[input]).collect())
        .collect();
    let product: usize = projections.iter().map(BTreeSet::len).product();
    let unique: BTreeSet<&Vec<usize>> = combinations.iter().collect();
    // Every combination of the projections occurs: one conjunction.
    if unique.len() == product {
        return vec![
            projections
                .into_iter()
                .enumerate()
                .filter(|(input, values)| values.len() < sizes[*input])
                .collect(),
        ];
    }
    // Otherwise split on an input with several values, and join again the
    // parts that differ only in that input.
    let input = (0..sizes.len())
        .find(|input| projections[*input].len() > 1)
        .expect("several combinations differ in some input");
    let mut parts: Cover = Vec::new();
    for value in &projections[input] {
        let group: Vec<Vec<usize>> = combinations
            .iter()
            .filter(|each| each[input] == *value)
            .cloned()
            .collect();
        for mut conjunction in cover(&group, sizes) {
            conjunction.insert(input, BTreeSet::from([*value]));
            let rest = |conjunction: &BTreeMap<usize, BTreeSet<usize>>| {
                let mut rest = conjunction.clone();
                rest.remove(&input);
                rest
            };
            match parts
                .iter_mut()
                .find(|part| rest(part) == rest(&conjunction))
            {
                Some(part) => part.entry(input).or_default().insert(*value),
                None => {
                    parts.push(conjunction);
                    true
                }
            };
        }
    }
    for part in &mut parts {
        if part
            .get(&input)
            .is_some_and(|values| values.len() == sizes[input])
        {
            part.remove(&input);
        }
    }
    parts
}

fn render_guard(
    cover: &Cover,
    names: &[&str],
    domains: &[(Vec<Value>, bool)],
    shown: &[bool],
) -> String {
    let conjunctions: Vec<Vec<String>> = cover
        .iter()
        .map(|conjunction| {
            conjunction
                .iter()
                .filter(|(input, _)| shown[**input])
                .map(|(input, values)| {
                    let name = names[*input];
                    let (domain, _) = &domains[*input];
                    let literal = |value: usize| match &domain[value] {
                        Value::Bool(true) => name.to_owned(),
                        Value::Bool(false) => format!("not {name}"),
                        other => format!("{name} = {other}"),
                    };
                    let excluded: Vec<usize> = (0..domain.len())
                        .filter(|value| !values.contains(value))
                        .collect();
                    match values.iter().copied().collect::<Vec<_>>().as_slice() {
                        [only] => literal(*only),
                        // Most values: name the few that are left out.
                        several if excluded.len() < several.len() => excluded
                            .iter()
                            .map(|value| format!("{name} <> {}", domain[*value]))
                            .collect::<Vec<_>>()
                            .join(" and "),
                        several => format!(
                            "({})",
                            several
                                .iter()
                                .map(|value| literal(*value))
                                .collect::<Vec<_>>()
                                .join(" or ")
                        ),
                    }
                })
                .collect()
        })
        .collect();
    // A conjunction without conditions allows every input.
    if conjunctions.iter().any(Vec::is_empty) {
        return String::new();
    }
    let several = conjunctions.len() > 1;
    conjunctions
        .iter()
        .map(|literals| {
            let text = literals.join(" and ");
            if several && literals.len() > 1 {
                format!("({text})")
            } else {
                text
            }
        })
        .collect::<Vec<_>>()
        .join(" or ")
}
