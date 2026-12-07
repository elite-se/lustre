//! The proof engines: bounded model checking and k-induction.
//!
//! For k = 0, 1, 2, ... the engine asks the solver two questions about every
//! property that is still open:
//!
//! - **Base.** Can the property be false in step k of a run that starts in the
//!   first step? If so, the solver's model is a counterexample.
//! - **Step.** Take k + 1 consecutive steps anywhere after the first step of a
//!   run. If the property holds in the first k of them, can it be false in
//!   the last? If not, and the base held for the steps 0 to k, the property
//!   holds in every step of every run.
//!
//! The two questions go to two solver sessions, because both are asked
//! incrementally and their assertions must not mix.
//!
//! A proved property is true in every step, so the step session may assume it
//! from then on. That helps with properties that are not inductive on their
//! own.
//!
//! What k-induction has not decided after [`INVARIANT_AFTER`] steps goes on
//! with help. Simple invariants from templates (see [`crate::invgen`]) are
//! assumed from then on, and an IC3 engine, Z3's Spacer, looks for an
//! inductive invariant that implies the property (see [`crate::chc`]). Each
//! query of the two has a session of its own.

use std::collections::BTreeMap;

use crate::encode::{Mode, Position, System, Unrolling};
use crate::smt::{Satisfiability, Solver, SolverError, SolverSession};
use crate::smt::{Term, field_symbol};
use crate::trace::{Column, Role, Trace, simulate};
use crate::types::Size;
use crate::types::Type;
use crate::value::Value;
use crate::{Analysis, Span};
use lustre_parser::ast;
use num_bigint::BigInt;
use num_traits::ToPrimitive;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProveOptions {
    /// The largest k that is tried.
    pub max_depth: usize,
    /// How long the invariant engine may look for each property, in
    /// milliseconds; `None` switches it off.
    pub invariant_timeout_ms: Option<u64>,
    /// Whether invariants from templates help the induction and the
    /// invariant engine.
    pub invariant_templates: bool,
}

impl Default for ProveOptions {
    fn default() -> Self {
        Self {
            max_depth: 50,
            invariant_timeout_ms: Some(20_000),
            invariant_templates: true,
        }
    }
}

/// After k-induction has tried this many steps, the invariant engine takes
/// what is still open. Shallow counterexamples and easy proofs come first.
pub const INVARIANT_AFTER: usize = 4;

/// The invariants from templates are this many steps inductive.
const INVARIANT_DEPTH: usize = 2;

/// Whether the interpreter agrees with a counterexample.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Replay {
    /// Run on the counterexample's inputs, the interpreter finds the property
    /// false in the same step.
    Confirmed,
    /// The interpreter cannot decide, for the reason given.
    Undetermined(String),
    /// The interpreter finds the property true. The encoding or the
    /// interpreter is wrong.
    Contradicted,
}

/// What a property is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `check e;` or `--%PROPERTY e;`.
    Property,
    /// A variable of a subrange type stays in its range.
    Subrange,
    /// An assumption of a called node's contract, checked at the call.
    Assumption,
    /// A guarantee of a contract.
    Guarantee,
    /// An `ensure` of mode `mode`: it holds whenever the mode is active.
    Ensure { mode: String },
    /// Whether mode `mode` is active in some step of some run. Its verdict is
    /// [`Verdict::Reachable`] or [`Verdict::Unreachable`].
    ModeReachable { mode: String },
    /// In every step, one of the modes of the contract is active.
    OneModeActive,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The property holds in every step of every run. It is `depth`-inductive,
    /// or, without a depth, implied by an inductive invariant that the
    /// invariant engine found.
    Valid { depth: Option<usize> },
    /// The property is false in step `step` of the run in `trace`.
    Falsified {
        step: usize,
        /// The inputs, the outputs and the local variables of the node.
        trace: Trace,
        replay: Replay,
    },
    /// A mode is active in step `step` of the run in `trace`.
    Reachable { step: usize, trace: Trace },
    /// A mode is active in no step of any run.
    Unreachable,
    /// Neither proved nor refuted, for the reason given.
    Unknown(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// Where the property is written.
    pub span: Span,
    pub name: Option<String>,
    pub kind: Kind,
    /// For an item of a contract: the contract, as a user names it, such as
    /// "contract `spec`" or "the contract of `n`".
    pub contract: Option<String>,
    /// Whether the node's contract was analysed alone, without its body.
    pub contract_alone: bool,
    /// For a property of a called node: the chain of calls that leads to its
    /// instance, such as `top/counter@120`.
    pub instance: Option<String>,
    pub verdict: Verdict,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProveError(pub String);

impl std::fmt::Display for ProveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ProveError {}

impl From<SolverError> for ProveError {
    fn from(error: SolverError) -> Self {
        ProveError(format!("solver: {error}"))
    }
}

impl From<String> for ProveError {
    fn from(error: String) -> Self {
        ProveError(error)
    }
}

/// Tries to prove or refute every property of `node`. `base` and `step` are
/// two fresh sessions with the same solver; `open_session` opens a fresh session for
/// each query of the invariant engine.
pub async fn prove<B: SolverSession, S: SolverSession, H: SolverSession>(
    analysis: &Analysis,
    node: &str,
    base: B,
    step: S,
    open_session: &mut dyn FnMut() -> Result<H, SolverError>,
    options: &ProveOptions,
) -> Result<Vec<Outcome>, ProveError> {
    if analysis.has_errors() {
        return Err(ProveError("the program has errors".to_owned()));
    }
    // As in Kind 2: the node with everything it calls, and, if its contract
    // has modes, the contract alone. An imported node has its contract only.
    let whole = System::new(analysis, node)?;
    let imported = analysis
        .program
        .nodes()
        .any(|each| each.name.name == node && each.imported);
    let mut systems = Vec::new();
    if !imported {
        systems.push(whole);
    }
    let alone = System::contract_alone(analysis, node)?;
    if alone.root_has_modes() {
        systems.push(alone);
    }
    systems.retain(|system| !system.properties.is_empty());
    let Some(first) = systems.first() else {
        return Ok(Vec::new());
    };

    let mut base = Solver::start(base).await?;
    let mut step = Solver::start(step).await?;
    for sort in first.sorts() {
        base.declare_sort(&sort).await?;
        step.declare_sort(&sort).await?;
    }
    for enumeration in first.enums() {
        base.declare_enum(&enumeration.name, &enumeration.variants)
            .await?;
        step.declare_enum(&enumeration.name, &enumeration.variants)
            .await?;
    }
    for (record, fields) in first.records() {
        base.declare_record(&record, &fields).await?;
        step.declare_record(&record, &fields).await?;
    }
    for (_, solver_name, sort) in first.free_constants() {
        base.declare(&solver_name, &sort).await?;
        step.declare(&solver_name, &sort).await?;
    }

    let mut outcomes = Vec::new();
    for system in &systems {
        // Each system in a scope of its own, so that nothing of one is
        // assumed in the next.
        base.push().await?;
        step.push().await?;
        outcomes.extend(
            check_system(
                analysis,
                node,
                system,
                &mut base,
                &mut step,
                open_session,
                options,
            )
            .await?,
        );
        base.pop().await?;
        step.pop().await?;
    }
    Ok(outcomes)
}

/// Tries to prove or refute every property of `system`, by bounded model
/// checking and k-induction.
async fn check_system<B: SolverSession, S: SolverSession, H: SolverSession>(
    analysis: &Analysis,
    node: &str,
    system: &System<'_>,
    base: &mut Solver<B>,
    step: &mut Solver<S>,
    open_session: &mut dyn FnMut() -> Result<H, SolverError>,
    options: &ProveOptions,
) -> Result<Vec<Outcome>, ProveError> {
    let mut verdicts: Vec<Option<Verdict>> = vec![None; system.properties.len()];
    let outcomes = |verdicts: Vec<Option<Verdict>>, fallback: &dyn Fn() -> Verdict| {
        system
            .properties
            .iter()
            .zip(verdicts)
            .enumerate()
            .map(|(index, (property, verdict))| {
                let verdict = verdict.unwrap_or_else(fallback);
                // A mode is reachable if "it is never active" is false.
                let verdict = match (&property.kind, verdict) {
                    (Kind::ModeReachable { .. }, Verdict::Falsified { step, trace, .. }) => {
                        Verdict::Reachable { step, trace }
                    }
                    (Kind::ModeReachable { .. }, Verdict::Valid { .. }) => Verdict::Unreachable,
                    (_, verdict) => verdict,
                };
                Outcome {
                    span: property.span,
                    name: property.name.clone(),
                    kind: property.kind.clone(),
                    contract: system.contract_of(index),
                    contract_alone: system.is_contract_alone(),
                    instance: system.path_of(property).map(str::to_owned),
                    verdict,
                }
            })
            .collect()
    };
    let mut base_run = Unrolling::new(system, Mode::Initial);
    let mut step_run = Unrolling::new(system, Mode::Arbitrary);

    // The properties that are proved, to be assumed in the step session.
    let mut proved: Vec<usize> = Vec::new();
    // The called imported nodes whose assumptions are not proved yet: until
    // they are, the step session cannot take them to have held before.
    let mut doubted: Vec<(usize, Term)> = step_run.assumed_before();
    // The invariants from templates, once they are generated.
    let mut invariants: Vec<crate::invgen::Candidate> = Vec::new();

    for k in 0..=options.max_depth {
        add_position(base, base_run.position(k)?).await?;
        add_position(step, step_run.position(k)?).await?;
        // An imported node's assumptions, once they hold in every step, held
        // before the steps that the induction looks at.
        let mut settled = Vec::new();
        for (owner, before) in &doubted {
            let open = system
                .properties
                .iter()
                .enumerate()
                .any(|(index, property)| {
                    property.owner == *owner
                        && property.kind == Kind::Assumption
                        && !proved.contains(&index)
                });
            if !open {
                step.assert(before).await?;
                settled.push(*owner);
            }
        }
        doubted.retain(|(owner, _)| !settled.contains(owner));
        for &index in &proved {
            let holds = step_run.property(index, k)?;
            declare_pending(step, &mut step_run).await?;
            step.assert(&holds).await?;
        }
        for invariant in &invariants {
            step.assert(&invariant.at(k)).await?;
        }

        // Base: is the property false in step k?
        let open: Vec<usize> = (0..verdicts.len())
            .filter(|index| verdicts[*index].is_none())
            .collect();
        for index in open {
            let holds = base_run.property(index, k)?;
            declare_pending(base, &mut base_run).await?;
            base.note(&format!(
                "base case, step {k}, {}: sat means the property is false in step {k} of a run",
                describe(system, index)
            ));
            base.push().await?;
            base.assert(&holds.clone().negated()).await?;
            match base.check().await? {
                Satisfiability::Sat => {
                    verdicts[index] =
                        Some(counterexample(analysis, node, system, base, index, k).await?);
                    base.pop().await?;
                }
                Satisfiability::Unsat => {
                    base.pop().await?;
                    // It holds in step k of every run; later checks may use that.
                    base.assert(&holds).await?;
                }
                Satisfiability::Unknown => {
                    base.pop().await?;
                    verdicts[index] = Some(Verdict::Unknown(format!(
                        "the solver could not decide whether the property can be false in step {k}"
                    )));
                }
            }
        }

        // Once, for what is still open: invariants from templates, which the
        // induction assumes from then on.
        let open: Vec<usize> = (0..verdicts.len())
            .filter(|index| verdicts[*index].is_none())
            .collect();
        let helped = k == INVARIANT_AFTER.min(options.max_depth) && !open.is_empty();
        if helped && options.invariant_templates {
            invariants = crate::invgen::invariants(system, open_session, INVARIANT_DEPTH).await?;
            for invariant in &invariants {
                for position in 0..=k {
                    step.assert(&invariant.at(position)).await?;
                }
            }
        }

        // Step: does holding in k consecutive steps force the next one?
        for index in open {
            // Build every term first: a term can introduce constants, and those
            // must be declared outside the scope that `pop` removes.
            let mut assumed = Vec::new();
            for earlier in 0..k {
                assumed.push(step_run.property(index, earlier)?);
            }
            let holds = step_run.property(index, k)?;
            declare_pending(step, &mut step_run).await?;
            step.note(&format!(
                "inductive step, k = {k}, {}: unsat means the property is {k}-inductive",
                describe(system, index)
            ));
            step.push().await?;
            for earlier in &assumed {
                step.assert(earlier).await?;
            }
            step.assert(&holds.negated()).await?;
            let result = step.check().await?;
            step.pop().await?;
            if result == Satisfiability::Unsat {
                verdicts[index] = Some(Verdict::Valid { depth: Some(k) });
                proved.push(index);
                for position in 0..=k {
                    let holds = step_run.property(index, position)?;
                    step.assert(&holds).await?;
                }
            }
        }

        // Then, once, the invariant engine for what is still open. A property
        // that it proves is assumed from then on, by it and by the induction.
        if helped && let Some(timeout) = options.invariant_timeout_ms {
            let facts: Vec<Term> = invariants.iter().map(|invariant| invariant.at(0)).collect();
            let open: Vec<usize> = (0..verdicts.len())
                .filter(|index| verdicts[*index].is_none())
                .collect();
            for index in open {
                let found =
                    invariant(system, index, &proved, &facts, open_session, timeout).await?;
                if found == Satisfiability::Sat {
                    verdicts[index] = Some(Verdict::Valid { depth: None });
                    proved.push(index);
                    for position in 0..=k {
                        let holds = step_run.property(index, position)?;
                        declare_pending(step, &mut step_run).await?;
                        step.assert(&holds).await?;
                    }
                }
            }
        }

        if verdicts.iter().all(Option::is_some) {
            break;
        }
    }

    let max_depth = options.max_depth;
    Ok(outcomes(verdicts, &|| {
        Verdict::Unknown(format!(
            "no counterexample of up to {} steps exists, and the property is not {max_depth}-inductive",
            max_depth + 1
        ))
    }))
}

/// Asks the invariant engine whether an inductive invariant implies property
/// `index`, with the properties in `proved` as lemmas: `Sat` if it finds one,
/// `Unsat` if a run makes the property false, `Unknown` if it cannot tell in
/// `timeout` milliseconds, or if the property is out of its reach. The
/// `facts`, terms at position 0, hold in every step.
async fn invariant<H: SolverSession>(
    system: &System<'_>,
    index: usize,
    proved: &[usize],
    facts: &[Term],
    open: &mut dyn FnMut() -> Result<H, SolverError>,
    timeout: u64,
) -> Result<Satisfiability, ProveError> {
    let horn = match crate::chc::Horn::for_property(system, index, proved, facts) {
        Ok(horn) => horn,
        // Out of its reach: k-induction goes on alone.
        Err(_) => return Ok(Satisfiability::Unknown),
    };
    // A solver without the logic of Horn clauses has no such engine.
    let Ok(mut solver) = Solver::start_horn(open()?, timeout).await else {
        return Ok(Satisfiability::Unknown);
    };
    solver.note(&format!(
        "invariant engine, {}: sat means an inductive invariant implies the property",
        describe(system, index)
    ));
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
    for command in &horn.commands {
        solver.raw(command).await?;
    }
    Ok(solver.check().await?)
}

/// A property as a note names it: by its number, counted from 1, and its
/// name if it has one.
fn describe(system: &System<'_>, index: usize) -> String {
    let property = &system.properties[index];
    let what = match &property.name {
        Some(name) => format!("property {} \"{name}\"", index + 1),
        None => format!("property {}", index + 1),
    };
    match system.path_of(property) {
        Some(path) => format!("{what} in {path}"),
        None => what,
    }
}

async fn add_position<S: SolverSession>(
    solver: &mut Solver<S>,
    position: Position,
) -> Result<(), SolverError> {
    for (name, sort) in &position.declarations {
        solver.declare(name, sort).await?;
    }
    for constraint in &position.constraints {
        solver.assert(constraint).await?;
    }
    Ok(())
}

/// Declares the fresh constants that building a property term introduced.
async fn declare_pending<S: SolverSession>(
    solver: &mut Solver<S>,
    run: &mut Unrolling<'_>,
) -> Result<(), SolverError> {
    for (name, sort) in run.take_pending() {
        solver.declare(&name, &sort).await?;
    }
    Ok(())
}

/// The value of `term`, an array or a record of type `ty`, in the last model:
/// the sizes of the arrays first, then every scalar inside at once.
async fn structured_value<'a, S: SolverSession>(
    solver: &mut Solver<S>,
    system: &'a System<'a>,
    term: Term,
    ty: &'a Type,
    step: usize,
) -> Result<Value, ProveError> {
    const MOST: usize = 10_000;
    // The sizes that depend on an input, by their text.
    let mut symbolic: Vec<(&'a str, &'a ast::Expr)> = Vec::new();
    collect_sizes(ty, &mut symbolic);
    let mut unrolling = Unrolling::new(system, Mode::Initial);
    let mut size_terms = Vec::new();
    for (_, expr) in &symbolic {
        size_terms.push(unrolling.term(0, expr, step)?.remove(0));
    }
    let values = solver.evaluate(&size_terms).await?;
    let sizes: HashMap<&str, usize> = symbolic
        .iter()
        .zip(values)
        .map(|((text, _), value)| match value {
            Value::Int(size) => (*text, size.to_usize().unwrap_or(0)),
            _ => (*text, 0),
        })
        .collect();

    let mut leaves = Vec::new();
    let shape = plan(term, ty, &sizes, &mut leaves);
    if leaves.len() > MOST {
        return Ok(Value::Nil);
    }
    let terms: Vec<Term> = leaves.iter().map(|(term, _)| term.clone()).collect();
    let mut values = solver
        .evaluate(&terms)
        .await?
        .into_iter()
        .zip(leaves.iter().map(|(_, ty)| *ty))
        .map(|(value, ty)| value.as_type(ty));
    Ok(assemble(&shape, &mut values))
}

/// What a value is made of: scalars, arrays and records.
enum Shape {
    Scalar,
    Array(Vec<Shape>),
    Record(Vec<(String, Shape)>),
}

fn collect_sizes<'a>(ty: &'a Type, out: &mut Vec<(&'a str, &'a ast::Expr)>) {
    match ty {
        Type::Array(element, size) => {
            if let Size::Symbolic(text, expr) = size
                && !out.iter().any(|(known, _)| known == text)
            {
                out.push((text, expr));
            }
            collect_sizes(element, out);
        }
        Type::Record(record) => record
            .fields
            .iter()
            .for_each(|(_, field)| collect_sizes(field, out)),
        _ => {}
    }
}

/// The shape of `term` of type `ty`, with its scalars in `leaves`, in order.
fn plan<'a>(
    term: Term,
    ty: &'a Type,
    sizes: &HashMap<&str, usize>,
    leaves: &mut Vec<(Term, &'a Type)>,
) -> Shape {
    match ty {
        Type::Array(element, size) => {
            let count = match size {
                Size::Known(size) => usize::try_from(*size).unwrap_or(0),
                Size::Symbolic(text, _) => sizes.get(text.as_str()).copied().unwrap_or(0),
            };
            Shape::Array(
                (0..count)
                    .map(|at| {
                        let element_term =
                            Term::App("select", vec![term.clone(), Term::Int(BigInt::from(at))]);
                        plan(element_term, element, sizes, leaves)
                    })
                    .collect(),
            )
        }
        Type::Record(record) => Shape::Record(
            record
                .fields
                .iter()
                .map(|(field, field_type)| {
                    let accessor = field_symbol(&record.name, field);
                    let field_term = Term::Call(accessor, vec![term.clone()]);
                    (field.clone(), plan(field_term, field_type, sizes, leaves))
                })
                .collect(),
        ),
        _ => {
            leaves.push((term, ty));
            Shape::Scalar
        }
    }
}

fn assemble(shape: &Shape, values: &mut dyn Iterator<Item = Value>) -> Value {
    match shape {
        Shape::Scalar => values.next().unwrap_or(Value::Nil),
        Shape::Array(elements) => Value::Array(
            elements
                .iter()
                .map(|element| assemble(element, values))
                .collect(),
        ),
        Shape::Record(fields) => Value::Record(
            fields
                .iter()
                .map(|(name, field)| (name.clone(), assemble(field, values)))
                .collect(),
        ),
    }
}

/// Reads the run that the solver found and checks it with the interpreter.
async fn counterexample<S: SolverSession>(
    analysis: &Analysis,
    node: &str,
    system: &System<'_>,
    solver: &mut Solver<S>,
    property: usize,
    k: usize,
) -> Result<Verdict, ProveError> {
    let types = analysis.symbols.variables.get(node);
    let mut trace = Trace::default();
    for step in 0..=k {
        let (inputs, others) = system.observed(step);
        if step == 0 {
            let column = |name: &String, role| Column {
                name: name.clone(),
                ty: types
                    .and_then(|types| types.get(name))
                    .cloned()
                    .unwrap_or(Type::Error),
                role,
            };
            let signature = analysis.symbols.nodes.get(node);
            let is_output = |name: &String| {
                signature.is_some_and(|signature| {
                    signature.outputs.iter().any(|(output, _)| output == name)
                })
            };
            trace.columns = inputs
                .iter()
                .map(|(name, _)| column(name, Role::Input))
                .chain(others.iter().map(|(name, _)| {
                    column(
                        name,
                        if is_output(name) {
                            Role::Output
                        } else {
                            Role::Local
                        },
                    )
                }))
                .collect();
        }
        let names: Vec<String> = inputs
            .iter()
            .chain(&others)
            .map(|(_, solver_name)| solver_name.clone())
            .collect();
        // A machine integer comes back as bits; its column gives its sign.
        let values = solver.values(&names).await?;
        let mut row: Vec<Value> = values
            .into_iter()
            .zip(&trace.columns)
            .map(|(value, column)| value.as_type(&column.ty))
            .collect();
        // An array or a record comes back in the solver's terms; its
        // scalars are read one by one.
        for (at, column) in trace.columns.iter().enumerate() {
            let ty = types.and_then(|types| types.get(&column.name));
            if let Some(ty @ (Type::Array(..) | Type::Record(_))) = ty {
                let term = Term::var(names[at].clone());
                row[at] = structured_value(solver, system, term, ty, step).await?;
            }
        }
        trace.steps.push(row);
    }

    let free = system.free_constants();
    let names: Vec<String> = free
        .iter()
        .map(|(_, solver_name, _)| solver_name.clone())
        .collect();
    let constants: BTreeMap<String, Value> = free
        .iter()
        .zip(solver.values(&names).await?)
        .map(|((name, _, _), value)| {
            let ty = analysis.symbols.constants.get(name);
            (
                name.clone(),
                ty.map_or(value.clone(), |ty| value.as_type(ty)),
            )
        })
        .collect();

    // The interpreter shares no code with the encoding. If it finds the
    // property false in the same step, the counterexample is real.
    let checked = &system.properties[property];
    let not_run = if system.is_contract_alone() {
        Some("the run is of the contract alone, and the interpreter runs the node's body")
    } else if checked.owner != 0 {
        Some(
            "the property belongs to a called node, and the interpreter reports only the properties of the node it runs",
        )
    } else if matches!(checked.kind, Kind::ModeReachable { .. }) {
        Some("a mode is reached, and the interpreter reports properties only")
    } else {
        None
    };
    if let Some(reason) = not_run {
        return Ok(Verdict::Falsified {
            step: k,
            trace,
            replay: Replay::Undetermined(reason.to_owned()),
        });
    }
    let replay = match simulate(analysis, node, &trace.inputs(), Some(k + 1), &constants) {
        Err(error) => Replay::Undetermined(format!("the interpreter could not run it: {error}")),
        Ok(run) => {
            let result = run
                .properties
                .iter()
                .find(|result| result.span == checked.span);
            let first_false = result.and_then(|result| result.violated_at);
            let undefined = result.and_then(|result| result.undefined_at);
            if first_false == Some(k) {
                Replay::Confirmed
            } else if undefined.is_some_and(|step| step <= k) {
                Replay::Undetermined(
                    "the property reads a value that the program leaves open: a `pre` in the first step, \
                     or an element outside an array; the solver may give it any value"
                        .to_owned(),
                )
            } else {
                Replay::Contradicted
            }
        }
    };
    Ok(Verdict::Falsified {
        step: k,
        trace,
        replay,
    })
}
