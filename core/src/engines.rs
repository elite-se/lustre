//! The engines of a proof, and the board on which they share what they find.
//!
//! Four engines work on the properties of a system, each with sessions of its
//! own:
//!
//! - **Base case** (bounded model checking): can a property be false in step
//!   k of a run? Finds the counterexamples.
//! - **Induction**: if a property holds in k consecutive steps, must it hold
//!   in the next? Assumes what the board has proved.
//! - **Templates**: simple invariants (see [`crate::invgen`]), for the
//!   induction and the invariant engine to assume.
//! - **Invariant engine**: Z3's Spacer, an IC3 engine (see [`crate::chc`]).
//!
//! In parallel, the engines run at once: while one waits for its solver, the
//! others go on, and their solvers work side by side. Two rules keep that
//! sound. A property that induction proves `k`-inductive is valid only once
//! the base case has found it true in the steps 0 to k; until then nothing
//! assumes it. And an engine assumes only properties that are proved.
//!
//! In sequence, the engines take turns in a fixed order: for each k, the base
//! case, then the induction; at k = [`INVARIANT_AFTER`], the templates come
//! before the induction and the invariant engine after it. No two sessions
//! are ever busy at once, and the same program gets the same answers.

use std::cell::RefCell;
use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::task::{Poll, Waker};

use crate::Analysis;
use crate::encode::{Mode, System, Unrolling};
use crate::invgen::{self, Candidate};
use crate::prove::{
    INVARIANT_AFTER, ProveError, ProveOptions, SessionRole, Verdict, add_position, counterexample,
    declare_pending, describe, start_session,
};
use crate::smt::{Satisfiability, Solver, SolverError, SolverSession, Term};

/// The invariants from templates are this many steps inductive.
const INVARIANT_DEPTH: usize = 2;

/// What the engines share, for one system.
pub(crate) struct Shared<'a, H> {
    pub analysis: &'a Analysis,
    pub node: &'a str,
    pub system: &'a System<'a>,
    pub open: &'a dyn Fn(SessionRole) -> Result<H, SolverError>,
    pub options: &'a ProveOptions,
    board: RefCell<Board>,
    /// In sequence: the turns, in order. Empty in parallel.
    schedule: Vec<Turn>,
}

/// A turn of an engine, when the engines run in sequence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Base(usize),
    Templates,
    Step(usize),
    InvariantEngine,
}

#[derive(Default)]
struct Board {
    verdicts: Vec<Option<Verdict>>,
    /// The properties that induction proved `k`-inductive, as `(index, k)`,
    /// until the base case reaches step k.
    inductive: Vec<(usize, usize)>,
    /// The last step in which the base case found every open property true.
    base_reached: Option<usize>,
    /// The valid properties, in the order they were proved.
    proved: Vec<usize>,
    /// The invariants from templates, once they are known.
    invariants: Option<Vec<Candidate>>,
    /// Whether the invariant engine has done what it can.
    invariant_engine_done: bool,
    /// How often a property was proved or invariants were found: the
    /// induction can then prove more.
    news: usize,
    /// In sequence: the index of the current turn in the schedule.
    turn: usize,
    /// The engines that wait for the board to change.
    waiting: Vec<Waker>,
}

impl Board {
    /// Valid properties that induction proved, once the base case has caught
    /// up with them.
    fn confirm(&mut self) {
        let reached = self.base_reached;
        let before = self.proved.len();
        let verdicts = &mut self.verdicts;
        let proved = &mut self.proved;
        self.inductive.retain(|&(index, k)| {
            if verdicts[index].is_some() {
                return false;
            }
            if reached.is_some_and(|reached| reached >= k) {
                verdicts[index] = Some(Verdict::Valid { depth: Some(k) });
                proved.push(index);
                return false;
            }
            true
        });
        self.news += self.proved.len() - before;
    }

    /// Whether the engines other than the induction have done what they can:
    /// the base case up to `max_depth`, the templates and the invariant
    /// engine.
    fn others_done(&self, max_depth: usize) -> bool {
        self.base_reached == Some(max_depth)
            && self.invariants.is_some()
            && self.invariant_engine_done
    }

    fn changed(&mut self) {
        for waker in self.waiting.drain(..) {
            waker.wake();
        }
    }
}

impl<'a, H: SolverSession> Shared<'a, H> {
    pub(crate) fn new(
        analysis: &'a Analysis,
        node: &'a str,
        system: &'a System<'a>,
        open: &'a dyn Fn(SessionRole) -> Result<H, SolverError>,
        options: &'a ProveOptions,
    ) -> Self {
        let mut schedule = Vec::new();
        if !options.parallel {
            let helped = INVARIANT_AFTER.min(options.max_depth);
            for k in 0..=options.max_depth {
                schedule.push(Turn::Base(k));
                if k == helped && options.invariant_templates {
                    schedule.push(Turn::Templates);
                }
                schedule.push(Turn::Step(k));
                if k == helped && options.invariant_timeout_ms.is_some() {
                    schedule.push(Turn::InvariantEngine);
                }
            }
        }
        let board = Board {
            verdicts: vec![None; system.properties.len()],
            invariants: (!options.invariant_templates).then(Vec::new),
            invariant_engine_done: options.invariant_timeout_ms.is_none(),
            ..Board::default()
        };
        Self {
            analysis,
            node,
            system,
            open,
            options,
            board: RefCell::new(board),
            schedule,
        }
    }

    /// The verdicts so far, by property.
    pub(crate) fn into_verdicts(self) -> Vec<Option<Verdict>> {
        self.board.into_inner().verdicts
    }

    /// Runs the engines until every property is decided or every engine has
    /// done what it can.
    pub(crate) async fn run(&self) -> Result<(), ProveError> {
        type Engine<'e> = Pin<Box<dyn Future<Output = Result<(), ProveError>> + 'e>>;
        let mut engines: Vec<Option<Engine<'_>>> = vec![
            Some(Box::pin(self.base_case())),
            Some(Box::pin(self.induction())),
            Some(Box::pin(self.templates())),
            Some(Box::pin(self.invariant_engine())),
        ];
        poll_fn(|context| {
            for slot in &mut engines {
                if let Some(engine) = slot {
                    match engine.as_mut().poll(context) {
                        Poll::Ready(Err(error)) => return Poll::Ready(Err(error)),
                        Poll::Ready(Ok(())) => *slot = None,
                        Poll::Pending => {}
                    }
                }
                // What is still running has nothing left to do.
                if self.all_decided() {
                    return Poll::Ready(Ok(()));
                }
            }
            if engines.iter().all(Option::is_none) {
                Poll::Ready(Ok(()))
            } else {
                Poll::Pending
            }
        })
        .await
    }

    async fn base_case(&self) -> Result<(), ProveError> {
        let system = self.system;
        self.turn(Turn::Base(0)).await;
        let mut base = start_session(system, (self.open)(SessionRole::Base)?).await?;
        let mut run = Unrolling::new(system, Mode::Initial);
        for k in 0..=self.options.max_depth {
            self.turn(Turn::Base(k)).await;
            add_position(&mut base, run.position(k)?).await?;
            for index in self.open_properties() {
                if self.decided(index) {
                    continue;
                }
                let holds = run.property(index, k)?;
                declare_pending(&mut base, &mut run).await?;
                base.note(&format!(
                    "base case, step {k}, {}: sat means the property is false in step {k} of a run",
                    describe(system, index)
                ));
                base.push().await?;
                base.assert(&holds.clone().negated()).await?;
                match base.check().await? {
                    Satisfiability::Sat => {
                        let verdict =
                            counterexample(self.analysis, self.node, system, &mut base, index, k)
                                .await?;
                        base.pop().await?;
                        self.decide(index, verdict);
                    }
                    Satisfiability::Unsat => {
                        base.pop().await?;
                        // It holds in step k of every run; later checks may use that.
                        base.assert(&holds).await?;
                    }
                    Satisfiability::Unknown => {
                        base.pop().await?;
                        self.decide(
                            index,
                            Verdict::Unknown(format!(
                                "the solver could not decide whether the property can be false in step {k}"
                            )),
                        );
                    }
                }
            }
            self.update(|board| {
                board.base_reached = Some(k);
                board.confirm();
            });
            self.end_turn();
        }
        Ok(())
    }

    async fn induction(&self) -> Result<(), ProveError> {
        let system = self.system;
        self.turn(Turn::Step(0)).await;
        let mut step = start_session(system, (self.open)(SessionRole::Step)?).await?;
        let mut run = Unrolling::new(system, Mode::Arbitrary);
        let mut assumed = Assumed {
            // The called imported nodes whose assumptions are not proved yet:
            // until they are, the induction cannot take them to have held
            // before.
            doubted: run.assumed_before(),
            ..Assumed::default()
        };
        // What this engine proved inductive, valid or waiting for the base case.
        let mut claimed: Vec<usize> = Vec::new();
        let mut compression = Compression {
            enabled: self.options.path_compression,
            ..Compression::default()
        };
        let max_depth = self.options.max_depth;
        let mut seen = 0;
        for k in 0..=max_depth {
            self.turn(Turn::Step(k)).await;
            add_position(&mut step, run.position(k)?).await?;
            if k == 0 && compression.enabled {
                // Every memory, before the first state is compared: the
                // properties' own, and the ones that memories read.
                for index in 0..system.properties.len() {
                    run.property(index, 0)?;
                }
                run.memories(0)?;
            }
            if compression.enabled {
                match run.state_before(k)? {
                    Some(state) => compression.states.push(state),
                    None => compression.enabled = false,
                }
            }
            declare_pending(&mut step, &mut run).await?;
            for &index in &assumed.properties {
                let holds = run.property(index, k)?;
                declare_pending(&mut step, &mut run).await?;
                step.assert(&holds).await?;
            }
            for invariant in &assumed.invariants {
                step.assert(&invariant.at(k)).await?;
            }
            seen = self.board.borrow().news;
            self.step_checks(
                &mut step,
                &mut run,
                &mut assumed,
                &mut claimed,
                &mut compression,
                k,
            )
            .await?;
            self.end_turn();
        }
        // In parallel, the induction can get to its last k before the other
        // engines found what it needs. It tries again whenever they find more.
        if self.schedule.is_empty() {
            loop {
                self.until(|board| board.news != seen || board.others_done(max_depth))
                    .await;
                let news = self.board.borrow().news;
                if news == seen {
                    break;
                }
                seen = news;
                self.step_checks(
                    &mut step,
                    &mut run,
                    &mut assumed,
                    &mut claimed,
                    &mut compression,
                    max_depth,
                )
                .await?;
            }
        }
        Ok(())
    }

    /// The inductive step at k for every open property that this engine has
    /// not proved yet.
    async fn step_checks<S: SolverSession>(
        &self,
        step: &mut Solver<S>,
        run: &mut Unrolling<'_>,
        assumed: &mut Assumed,
        claimed: &mut Vec<usize>,
        compression: &mut Compression,
        k: usize,
    ) -> Result<(), ProveError> {
        for index in self.open_properties() {
            if self.decided(index) || claimed.contains(&index) {
                continue;
            }
            self.assume_news(step, run, assumed, k).await?;
            // Build every term first: a term can introduce constants, and
            // those must be declared outside the scope that `pop` removes.
            let mut earlier = Vec::new();
            for position in 0..k {
                earlier.push(run.property(index, position)?);
            }
            let holds = run.property(index, k)?;
            declare_pending(step, run).await?;
            step.note(&format!(
                "inductive step, k = {k}, {}: unsat means the property is {k}-inductive",
                describe(self.system, index)
            ));
            let result = loop {
                step.push().await?;
                for term in &earlier {
                    step.assert(term).await?;
                }
                step.assert(&holds.clone().negated()).await?;
                let result = step.check().await?;
                let loops = match result {
                    Satisfiability::Sat => compression.loops(step, k).await?,
                    _ => Vec::new(),
                };
                step.pop().await?;
                if loops.is_empty() {
                    break result;
                }
                // The run goes round a loop: a shorter one does without it.
                for distinct in loops {
                    step.assert(&distinct).await?;
                }
            };
            if result == Satisfiability::Unsat {
                claimed.push(index);
                self.update(|board| {
                    board.inductive.push((index, k));
                    board.confirm();
                });
            }
        }
        Ok(())
    }

    /// Asserts in the step session what the board has proved since the last
    /// call, in the positions 0 to k.
    async fn assume_news<S: SolverSession>(
        &self,
        step: &mut Solver<S>,
        run: &mut Unrolling<'_>,
        assumed: &mut Assumed,
        k: usize,
    ) -> Result<(), ProveError> {
        let (proved, invariants) = {
            let board = self.board.borrow();
            let invariants = match (&board.invariants, assumed.invariants.is_empty()) {
                (Some(invariants), true) => invariants.clone(),
                _ => Vec::new(),
            };
            (board.proved.clone(), invariants)
        };
        for index in proved {
            if assumed.properties.contains(&index) {
                continue;
            }
            for position in 0..=k {
                let holds = run.property(index, position)?;
                declare_pending(step, run).await?;
                step.assert(&holds).await?;
            }
            assumed.properties.push(index);
        }
        for invariant in &invariants {
            for position in 0..=k {
                step.assert(&invariant.at(position)).await?;
            }
        }
        assumed.invariants.extend(invariants);
        // An imported node's assumptions, once they hold in every step, held
        // before the steps that the induction looks at.
        let system = self.system;
        let mut settled = Vec::new();
        for (owner, before) in &assumed.doubted {
            let open = system
                .properties
                .iter()
                .enumerate()
                .any(|(index, property)| {
                    property.owner == *owner
                        && property.kind == crate::prove::Kind::Assumption
                        && !assumed.properties.contains(&index)
                });
            if !open {
                step.assert(before).await?;
                settled.push(*owner);
            }
        }
        assumed
            .doubted
            .retain(|(owner, _)| !settled.contains(owner));
        Ok(())
    }

    async fn templates(&self) -> Result<(), ProveError> {
        if !self.options.invariant_templates {
            return Ok(());
        }
        self.turn(Turn::Templates).await;
        let open = || (self.open)(SessionRole::Invariant);
        let invariants = invgen::invariants(self.system, &open, INVARIANT_DEPTH).await?;
        self.update(|board| {
            board.invariants = Some(invariants);
            board.news += 1;
        });
        self.end_turn();
        Ok(())
    }

    async fn invariant_engine(&self) -> Result<(), ProveError> {
        let Some(timeout) = self.options.invariant_timeout_ms else {
            return Ok(());
        };
        self.turn(Turn::InvariantEngine).await;
        // The invariants from templates make its work easier.
        self.until(|board| board.invariants.is_some()).await;
        let facts: Vec<Term> = self
            .board
            .borrow()
            .invariants
            .iter()
            .flatten()
            .map(|invariant| invariant.at(0))
            .collect();
        for index in self.open_properties() {
            let waiting = self
                .board
                .borrow()
                .inductive
                .iter()
                .any(|(each, _)| *each == index);
            if self.decided(index) || waiting {
                continue;
            }
            let proved = self.board.borrow().proved.clone();
            let open = || (self.open)(SessionRole::Invariant);
            let found = invariant(self.system, index, &proved, &facts, &open, timeout).await?;
            if found == Satisfiability::Sat {
                self.decide(index, Verdict::Valid { depth: None });
            }
        }
        self.update(|board| board.invariant_engine_done = true);
        self.end_turn();
        Ok(())
    }

    /// Waits for `turn`, in sequence; in parallel, every engine may go on.
    async fn turn(&self, turn: Turn) {
        if self.schedule.is_empty() {
            return;
        }
        let schedule = &self.schedule;
        self.until(|board| schedule.get(board.turn) == Some(&turn))
            .await;
    }

    fn end_turn(&self) {
        if !self.schedule.is_empty() {
            self.update(|board| board.turn += 1);
        }
    }

    /// Waits until `ready` holds of the board.
    async fn until(&self, ready: impl Fn(&Board) -> bool) {
        poll_fn(|context| {
            let mut board = self.board.borrow_mut();
            if ready(&board) {
                Poll::Ready(())
            } else {
                board.waiting.push(context.waker().clone());
                Poll::Pending
            }
        })
        .await;
    }

    fn update(&self, change: impl FnOnce(&mut Board)) {
        let mut board = self.board.borrow_mut();
        change(&mut board);
        board.changed();
    }

    /// Gives property `index` its verdict, unless another engine was first.
    fn decide(&self, index: usize, verdict: Verdict) {
        self.update(|board| {
            if board.verdicts[index].is_none() {
                if matches!(verdict, Verdict::Valid { .. }) {
                    board.proved.push(index);
                    board.news += 1;
                }
                board.verdicts[index] = Some(verdict);
            }
        });
    }

    fn decided(&self, index: usize) -> bool {
        self.board.borrow().verdicts[index].is_some()
    }

    fn all_decided(&self) -> bool {
        self.board.borrow().verdicts.iter().all(Option::is_some)
    }

    fn open_properties(&self) -> Vec<usize> {
        let board = self.board.borrow();
        (0..board.verdicts.len())
            .filter(|index| board.verdicts[*index].is_none())
            .collect()
    }
}

/// Path compression, as in Kind 2 (`--ind_compress`): a counterexample to
/// induction that goes round a loop, two positions that remember the same,
/// can do without the loop. A run that makes a property false for the first
/// time does so on a shortest path, without loops; so the induction may
/// assume that the positions it looks at remember different things.
/// Assumed only where a counterexample shows a loop, as Kind 2 does.
#[derive(Default)]
struct Compression {
    enabled: bool,
    /// What the system remembers before each position.
    states: Vec<Vec<Term>>,
    /// The pairs of positions already assumed to differ.
    distinct: Vec<(usize, usize)>,
}

impl Compression {
    /// For the solver's last model: that the positions up to k that remember
    /// the same differ, one term per pair not assumed yet.
    async fn loops<S: SolverSession>(
        &mut self,
        step: &mut Solver<S>,
        k: usize,
    ) -> Result<Vec<Term>, ProveError> {
        if !self.enabled || k == 0 {
            return Ok(Vec::new());
        }
        let terms: Vec<Term> = self.states[..=k].concat();
        let width = self.states[0].len();
        let values = step.evaluate(&terms).await?;
        let state = |at: usize| &values[at * width..(at + 1) * width];
        let mut found = Vec::new();
        for later in 1..=k {
            for earlier in 0..later {
                if state(earlier) == state(later) && !self.distinct.contains(&(earlier, later)) {
                    self.distinct.push((earlier, later));
                    let differ = self.states[earlier]
                        .iter()
                        .zip(&self.states[later])
                        .map(|(a, b)| a.clone().eq(b.clone()).negated())
                        .collect();
                    found.push(Term::or(differ));
                }
            }
        }
        Ok(found)
    }
}

/// What the step session assumes so far.
#[derive(Default)]
struct Assumed {
    properties: Vec<usize>,
    invariants: Vec<Candidate>,
    doubted: Vec<(usize, Term)>,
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
    open: &dyn Fn() -> Result<H, SolverError>,
    timeout: u64,
) -> Result<Satisfiability, ProveError> {
    let horn = match crate::chc::Horn::for_property(system, index, proved, facts) {
        Ok(horn) => horn,
        // Out of its reach: the other engines go on alone.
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
