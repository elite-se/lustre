//! Invariants from templates, for the induction and the invariant engine to
//! assume: simple facts that hold in every step, like Kind 2's invariant
//! generators find.
//!
//! The candidates are `b` and `not b` for every `bool` variable, and
//! `x >= c`, `x <= c` and `x = c` for every `int` and `real` variable and
//! every number written in the program. As in Houdini, the candidates that a
//! run makes false in its first `depth` steps go; then, while some candidate
//! can be false one step after `depth` steps in which all held, the ones
//! false there go too. What is left holds in every step: together, the
//! candidates are `depth`-inductive.

use std::collections::BTreeSet;

use lustre_parser::ast::ExprKind;
use num_bigint::BigInt;
use num_rational::BigRational;

use crate::encode::{Mode, System, Unrolling};
use crate::prove::ProveError;
use crate::smt::{Satisfiability, Solver, SolverError, SolverSession, Sort, Term};
use crate::value::{Value, parse_real};

/// The most numbers of one sort that the candidates use.
const MOST_NUMBERS: usize = 24;

/// A fact about one variable, at any position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Candidate {
    /// The variable's solver name without the position: `top/f@12.x`.
    variable: String,
    atom: Atom,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Atom {
    Is(bool),
    AtLeast(Term),
    AtMost(Term),
    Equals(Term),
}

impl Candidate {
    /// The fact at position `k`.
    pub(crate) fn at(&self, k: usize) -> Term {
        let variable = Term::var(format!("{}@{k}", self.variable));
        match &self.atom {
            Atom::Is(true) => variable,
            Atom::Is(false) => variable.negated(),
            Atom::AtLeast(number) => Term::App(">=", vec![variable, number.clone()]),
            Atom::AtMost(number) => Term::App("<=", vec![variable, number.clone()]),
            Atom::Equals(number) => variable.eq(number.clone()),
        }
    }
}

/// The candidates that hold in every step of every run of `system`.
pub(crate) async fn invariants<H: SolverSession>(
    system: &System<'_>,
    open_session: &mut dyn FnMut() -> Result<H, SolverError>,
    depth: usize,
) -> Result<Vec<Candidate>, ProveError> {
    let mut candidates = candidates(system)?;
    if candidates.is_empty() {
        return Ok(candidates);
    }

    // Base: what a run makes false in its first steps goes.
    let mut base = start(system, open_session()?).await?;
    base.note("invariant generation, base: sat means a candidate is false in a run");
    let mut run = Unrolling::new(system, Mode::Initial);
    for k in 0..depth {
        add_position(&mut base, &mut run, k).await?;
        loop {
            if candidates.is_empty() {
                return Ok(candidates);
            }
            let terms: Vec<Term> = candidates.iter().map(|candidate| candidate.at(k)).collect();
            if !drop_false(&mut base, &mut candidates, &terms).await? {
                break;
            }
        }
    }

    // Step: after `depth` steps in which all held, what can be false goes.
    let mut step = start(system, open_session()?).await?;
    step.note("invariant generation, step: unsat means the candidates are inductive");
    let mut run = Unrolling::new(system, Mode::Arbitrary);
    for k in 0..=depth {
        add_position(&mut step, &mut run, k).await?;
    }
    loop {
        if candidates.is_empty() {
            break;
        }
        step.push().await?;
        for earlier in 0..depth {
            for candidate in &candidates {
                step.assert(&candidate.at(earlier)).await?;
            }
        }
        let terms: Vec<Term> = candidates
            .iter()
            .map(|candidate| candidate.at(depth))
            .collect();
        let dropped = drop_false(&mut step, &mut candidates, &terms).await;
        step.pop().await?;
        if !dropped? {
            break;
        }
    }
    Ok(candidates)
}

/// Whether some candidate can be false, its term in `terms`; if so, the ones
/// that are false in the solver's model go.
async fn drop_false<S: SolverSession>(
    solver: &mut Solver<S>,
    candidates: &mut Vec<Candidate>,
    terms: &[Term],
) -> Result<bool, ProveError> {
    solver.push().await?;
    solver
        .assert(&Term::or(
            terms.iter().cloned().map(Term::negated).collect(),
        ))
        .await?;
    let result = solver.check().await?;
    let values = match result {
        Satisfiability::Sat => Some(solver.evaluate(terms).await?),
        _ => None,
    };
    solver.pop().await?;
    match (result, values) {
        (Satisfiability::Sat, Some(values)) => {
            let mut values = values.into_iter();
            candidates.retain(|_| values.next() != Some(Value::Bool(false)));
            Ok(true)
        }
        (Satisfiability::Unsat, _) => Ok(false),
        // The solver cannot tell: nothing is kept.
        _ => {
            candidates.clear();
            Ok(false)
        }
    }
}

async fn start<S: SolverSession>(system: &System<'_>, session: S) -> Result<Solver<S>, ProveError> {
    let mut solver = Solver::start(session).await?;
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
    for (_, name, sort) in system.free_constants() {
        solver.declare(&name, &sort).await?;
    }
    Ok(solver)
}

async fn add_position<S: SolverSession>(
    solver: &mut Solver<S>,
    run: &mut Unrolling<'_>,
    k: usize,
) -> Result<(), ProveError> {
    let position = run.position(k)?;
    for (name, sort) in &position.declarations {
        solver.declare(name, sort).await?;
    }
    for constraint in &position.constraints {
        solver.assert(constraint).await?;
    }
    Ok(())
}

/// Every candidate of `system`.
fn candidates(system: &System<'_>) -> Result<Vec<Candidate>, ProveError> {
    let mut run = Unrolling::new(system, Mode::Initial);
    let position = run.position(0)?;
    let (integers, reals) = numbers(system);
    let mut candidates = Vec::new();
    for (name, sort) in position.declarations {
        // A variable at position 0; what has no position never changes.
        let Some(variable) = name.strip_suffix("@0") else {
            continue;
        };
        let variable = variable.to_owned();
        let numbers = match sort {
            Sort::Bool => {
                for value in [true, false] {
                    candidates.push(Candidate {
                        variable: variable.clone(),
                        atom: Atom::Is(value),
                    });
                }
                continue;
            }
            Sort::Int => &integers,
            Sort::Real => &reals,
            _ => continue,
        };
        for number in numbers {
            for atom in [
                Atom::AtLeast(number.clone()),
                Atom::AtMost(number.clone()),
                Atom::Equals(number.clone()),
            ] {
                candidates.push(Candidate {
                    variable: variable.clone(),
                    atom,
                });
            }
        }
    }
    Ok(candidates)
}

/// The numbers written in the program, as `int` and as `real` terms, with 0.
fn numbers(system: &System<'_>) -> (Vec<Term>, Vec<Term>) {
    let mut integers: BTreeSet<BigInt> = BTreeSet::from([BigInt::from(0)]);
    let mut reals: BTreeSet<BigRational> = BTreeSet::from([BigRational::from_integer(0.into())]);
    system
        .analysis()
        .program
        .for_each_expr(&mut |expr| match &expr.kind {
            ExprKind::Int(text) => {
                if let Ok(value) = text.parse::<BigInt>() {
                    integers.insert(value);
                }
            }
            ExprKind::Real(text) => {
                if let Some(value) = parse_real(text) {
                    reals.insert(value);
                }
            }
            _ => {}
        });
    let integers = integers
        .into_iter()
        .take(MOST_NUMBERS)
        .map(Term::Int)
        .collect();
    let reals = reals
        .into_iter()
        .take(MOST_NUMBERS)
        .map(Term::Real)
        .collect();
    (integers, reals)
}
