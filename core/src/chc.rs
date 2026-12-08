//! A node as constrained Horn clauses, for a solver that looks for an
//! inductive invariant: Z3's Spacer, an IC3 engine.
//!
//! The state between two steps is whether the next step is the first, the
//! memory of every `pre` and `fby`, and what never changes: the inputs
//! declared `const` and the constants without a value. `Inv` is a relation
//! over the state; the clauses ask for one such that
//!
//! - every state before the first step is in `Inv`;
//! - a step from a state in `Inv` leads to a state in `Inv`;
//! - no step from a state in `Inv` makes the property false.
//!
//! If the solver finds `Inv` (`sat`), the property holds in every step of
//! every run. `unsat` means that some run makes it false; bounded model
//! checking then finds that run.

use crate::encode::{FIRST, Mode, System, Unrolling};
use crate::smt::{Sort, Term};

/// The clauses for one property, as SMT-LIB commands that follow the
/// declarations of the program's sorts.
pub(crate) struct Horn {
    /// `(declare-fun |Inv| ...)` and the three `(assert ...)`.
    pub commands: Vec<String>,
}

/// The name of the invariant relation.
const INV: &str = "Inv";

impl Horn {
    /// The clauses that prove property `index` of `system`, or why there are
    /// none. The properties `lemmas`, proved already, and the `facts`, terms
    /// at position 0, hold in every step.
    pub(crate) fn for_property(
        system: &System<'_>,
        index: usize,
        lemmas: &[usize],
        facts: &[Term],
    ) -> Result<Horn, String> {
        let mut step = Unrolling::new(system, Mode::Step);
        let mut position = step.position(0)?;
        let property = step.property(index, 0)?;
        for &lemma in lemmas {
            position.constraints.push(step.property(lemma, 0)?);
        }
        position.constraints.extend(facts.iter().cloned());
        let memories = step.memories(0)?;
        let mut declarations = position.declarations;
        declarations.extend(step.take_pending());
        position.constraints.extend(step.take_pending_constraints());

        // The state, and its value after the step.
        let mut state: Vec<(String, Sort)> = vec![(FIRST.to_owned(), Sort::Bool)];
        let mut next: Vec<Term> = vec![Term::Bool(false)];
        for memory in &memories {
            state.push((memory.name.clone(), memory.sort.clone()));
            next.push(memory.next.clone());
        }
        for (name, sort) in system.fixed_symbols(0) {
            next.push(Term::var(name.clone()));
            state.push((name, sort));
        }
        let free: Vec<(String, Sort)> = system
            .free_constants()
            .into_iter()
            .map(|(_, name, sort)| (name, sort))
            .collect();
        for (name, sort) in &free {
            state.push((name.clone(), sort.clone()));
            next.push(Term::var(name.clone()));
        }
        // Everything else that a step has.
        let step_vars: Vec<(String, Sort)> = declarations
            .into_iter()
            .filter(|(name, _)| !state.iter().any(|(known, _)| known == name))
            .collect();

        let constraints = Term::and(position.constraints);
        if constraints.has_quantifier()
            || property.has_quantifier()
            || next.iter().any(Term::has_quantifier)
        {
            return Err(
                "the step has a `forall`, for an array whose size depends on an input; \
                 the invariant engine does not handle it"
                    .to_owned(),
            );
        }
        let inv = |args: Vec<Term>| Term::Call(INV.to_owned(), args);
        let current: Vec<Term> = state
            .iter()
            .map(|(name, _)| Term::var(name.clone()))
            .collect();
        let all: Vec<(String, Sort)> = state.iter().chain(&step_vars).cloned().collect();
        let sorts: Vec<String> = state.iter().map(|(_, sort)| sort.to_string()).collect();

        let init = Term::Forall(
            state.clone(),
            Box::new(Term::App(
                "=>",
                vec![Term::var(FIRST), inv(current.clone())],
            )),
        );
        let preserved = Term::Forall(
            all.clone(),
            Box::new(Term::App(
                "=>",
                vec![
                    Term::and(vec![inv(current.clone()), constraints.clone()]),
                    inv(next),
                ],
            )),
        );
        let safe = Term::Forall(
            all,
            Box::new(Term::App(
                "=>",
                vec![
                    Term::and(vec![inv(current), constraints, property.negated()]),
                    Term::Bool(false),
                ],
            )),
        );
        Ok(Horn {
            commands: vec![
                format!("(declare-fun |{INV}| ({}) Bool)", sorts.join(" ")),
                format!("(assert {init})"),
                format!("(assert {preserved})"),
                format!("(assert {safe})"),
            ],
        })
    }
}
