//! The propagation engine, the one scheduler of the crate's propagators (D16).
//!
//! Propagators are grouped into classes, which the [`Engine`] runs in a fixed
//! priority order, cheapest first:
//!
//! 1. hard propagation, arc consistency on the ∞ entries of the edge
//!    matrices, in [`hard`];
//! 2. elimination, the reductions R0, RE and RI, with RII and RM as the
//!    [`Rules`] allow, in [`reductions`].
//!
//! Each step runs one propagator of the first class with queued work, so a
//! later class runs only when every earlier queue is empty. A global staged
//! propagator, such as VAC in S5, therefore needs no mechanism of its own: it
//! goes last as a class whose step is the whole stage.
//!
//! Like Gecode's propagators, these only remove options or move costs by
//! EPTs, so the order they run in can change the result but not its
//! soundness. The order is still fixed, with FIFO queues, so the same input
//! gives the same state (D18). Running to a fixpoint is a [`Stop`] policy, not
//! a requirement: a run that stops earlier leaves a sound, if weaker, state.
//!
//! Every write goes through the kernel of [`WorkingGraph`], and the engine
//! learns about changes by reading them back from the trail. A class handles
//! the consequences of its own writes itself and is told only of the others'
//! writes and of the caller's, as Gecode does not notify a propagator of its
//! own changes.

mod hard;
mod reductions;

use std::collections::VecDeque;

use campion_core::Cost;

use crate::model::NodeId;
use crate::working::{GraphChange, Mark, Observer, WorkingGraph};
use hard::HardPropagation;
use reductions::Reductions;
pub(crate) use reductions::Rules;

/// A node that propagation left without live options, so no assignment of
/// the graph has a finite cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Wipeout {
    pub(crate) node: NodeId,
}

/// The propagator classes an [`Engine`] runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Classes {
    /// Whether hard propagation runs.
    pub(crate) hard: bool,
    /// The elimination rules that run, if the elimination class runs.
    pub(crate) reductions: Option<Rules>,
}

impl Classes {
    /// The RN heuristic's classes: every elimination rule and nothing else.
    pub(crate) const HEURISTIC: Self = Self {
        hard: false,
        reductions: Some(Rules::ALL),
    };
}

/// When a run of the [`Engine`] stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stop {
    /// When no class has queued work.
    AtFixpoint,
    /// After this many steps, or at the fixpoint if that comes first. A step
    /// runs one propagator, so the budget counts work, not time (D18).
    #[cfg_attr(not(test), expect(dead_code, reason = "search will bound propagation by a budget"))]
    AfterSteps(u64),
}

/// How a run of the [`Engine`] ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Propagated {
    /// No class had queued work left.
    Fixpoint,
    /// The step budget ran out. The state may be weaker than the fixpoint.
    Stopped,
}

/// Runs the enabled propagator classes on a working graph in priority order.
///
/// The engine holds no state of the graph between runs: its queues are empty
/// whenever [`run`](Engine::run) returns, however the run ended, and it keeps
/// no position on the trail, which each run takes from its caller. It is
/// therefore not trailed, and the caller may undo the graph between runs.
/// Work still queued when a run stops early or wipes out is dropped, which
/// leaves a sound state that may be weaker than the fixpoint.
pub(crate) struct Engine {
    // The classes in priority order, cheapest first.
    hard: Option<HardPropagation>,
    reductions: Option<Reductions>,
}

/// Names a class, to tell it apart from the others when changes are passed
/// on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Hard,
    Reductions,
}

impl Engine {
    /// Creates an engine for `classes`, with every propagator of each class
    /// queued in id order, so that its first run propagates the whole graph.
    /// Later runs start only from the changes their caller names.
    pub(crate) fn new<C: Cost, Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>, classes: Classes) -> Self {
        Self {
            hard: classes.hard.then(|| HardPropagation::new(graph)),
            reductions: classes.reductions.map(|rules| Reductions::new(graph, rules)),
        }
    }

    /// Propagates on `graph` until `stop` says to stop or a domain empties.
    ///
    /// The run first wakes each class on the changes made since `since`,
    /// which is normally a mark the caller took before its own writes, such
    /// as an RN step or a decision. Then each step runs the next propagator of
    /// the first class with queued work, and wakes the other classes on what
    /// it changed.
    ///
    /// On a [`Wipeout`] the graph is left partly propagated, and the caller
    /// can undo to a mark taken before.
    pub(crate) fn run<C: Cost, Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        since: Mark,
        stop: Stop,
    ) -> Result<Propagated, Wipeout> {
        let result = self.propagate(graph, since, stop);
        self.clear();
        result
    }

    fn propagate<C: Cost, Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        since: Mark,
        stop: Stop,
    ) -> Result<Propagated, Wipeout> {
        self.notify(graph, since, None);
        let mut steps = 0;
        loop {
            if let Stop::AfterSteps(budget) = stop
                && steps == budget
            {
                return Ok(Propagated::Stopped);
            }
            let before = graph.mark();
            let Some(ran) = self.step(graph)? else {
                return Ok(Propagated::Fixpoint);
            };
            steps += 1;
            self.notify(graph, before, Some(ran));
        }
    }

    /// Runs the next propagator of the first class with queued work, and
    /// returns that class, or `None` if no class has queued work.
    fn step<C: Cost, Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
    ) -> Result<Option<Class>, Wipeout> {
        if let Some(hard) = &mut self.hard
            && hard.step(graph)?
        {
            return Ok(Some(Class::Hard));
        }
        if let Some(reductions) = &mut self.reductions
            && reductions.step(graph)?
        {
            return Ok(Some(Class::Reductions));
        }
        Ok(None)
    }

    /// Wakes every class but `ran`, the class that made them, on the changes
    /// made since `since`, oldest first.
    fn notify<C: Cost, Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, since: Mark, ran: Option<Class>) {
        for change in graph.changes_since(since) {
            if let Some(hard) = &mut self.hard
                && ran != Some(Class::Hard)
            {
                hard.notify(graph, change);
            }
            if let Some(reductions) = &mut self.reductions
                && ran != Some(Class::Reductions)
            {
                reductions.notify(graph, change);
            }
        }
    }

    fn clear(&mut self) {
        if let Some(hard) = &mut self.hard {
            hard.clear();
        }
        if let Some(reductions) = &mut self.reductions {
            reductions.clear();
        }
    }
}

/// A class of propagators that share a priority and queue their own work.
trait PropagatorClass {
    /// Queues the propagators that `change`, made outside the class, can
    /// wake. The graph is read after the change, and possibly after later
    /// ones.
    fn notify<C: Cost, Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, change: GraphChange);

    /// Runs the next queued propagator, which queues whatever its own writes
    /// can wake in this class. Returns whether anything was queued.
    fn step<C: Cost, Obs: Observer<C>>(&mut self, graph: &mut WorkingGraph<'_, C, Obs>) -> Result<bool, Wipeout>;

    /// Drops all queued work.
    fn clear(&mut self);
}

/// A FIFO queue of indices, each queued at most once at a time.
#[derive(Debug, Default)]
struct Worklist {
    queue: VecDeque<usize>,
    queued: Vec<bool>,
}

impl Worklist {
    /// Returns a queue holding every index below `len` in ascending order.
    fn full(len: usize) -> Self {
        Self {
            queue: (0..len).collect(),
            queued: vec![true; len],
        }
    }

    /// Queues `index` unless it is already queued.
    fn push(&mut self, index: usize) {
        // Reductions create edges, so edge indices grow.
        if index >= self.queued.len() {
            self.queued.resize(index + 1, false);
        }
        if !self.queued[index] {
            self.queued[index] = true;
            self.queue.push_back(index);
        }
    }

    fn pop(&mut self) -> Option<usize> {
        let index = self.queue.pop_front()?;
        self.queued[index] = false;
        Some(index)
    }

    fn clear(&mut self) {
        for index in self.queue.drain(..) {
            self.queued[index] = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use campion_testkit::property_config;
    use proptest::prelude::*;
    use proptest::sample::Index;
    use proptest::test_runner::TestCaseError;

    use super::*;
    use crate::bitset::Bitset;
    use crate::generators::{Uniform, uniform};
    use crate::model::Instance;
    use crate::working::Reason;

    const HARD: Classes = Classes {
        hard: true,
        reductions: None,
    };

    /// Hard propagation and each set of elimination rules that search or the
    /// heuristic runs.
    const CONFIGURATIONS: [Classes; 3] = [
        HARD,
        Classes {
            hard: true,
            reductions: Some(Rules {
                degree_two: false,
                merge: false,
            }),
        },
        Classes {
            hard: true,
            reductions: Some(Rules::ALL),
        },
    ];

    /// Instances from [`uniform`] with many ∞ costs, small enough for brute
    /// force. They have no parallel edges.
    fn generated() -> impl Strategy<Value = Instance<i64>> {
        (1..=6_usize, 1..=4_usize, 0..=100_u32, 0..=40_u32, any::<u64>()).prop_map(
            |(nodes, max_options, edge_percent, forbidden_percent, seed)| {
                let parameters = Uniform {
                    nodes,
                    max_options,
                    edge_percent,
                    forbidden_percent,
                    max_magnitude: 5,
                };
                uniform(&parameters, seed, |draw| draw).unwrap()
            },
        )
    }

    /// A drawn node and option, for a decision that removes the option.
    type Draw = (Index, Index);

    /// Removes the option that `draw` picks, as a decision, if its node is
    /// not eliminated and has another live option. Returns the node and
    /// option it removed.
    fn decide(graph: &mut WorkingGraph<'_, i64>, (node, option): Draw) -> Option<(NodeId, usize)> {
        let node = NodeId::new(node.index(graph.node_count()));
        let option = option.index(graph.domain(node).len());
        let is_decidable =
            !graph.is_eliminated(node) && graph.domain(node).contains(option) && graph.domain(node).count() > 1;
        is_decidable.then(|| {
            graph.remove_option(node, option, Reason::Decision);
            (node, option)
        })
    }

    /// Returns the arc-consistency closure of the ∞ costs of `instance`
    /// within `domains`, computed from the instance's tables alone: it removes
    /// options with an ∞ unary cost, and options whose cost with every live
    /// option across some edge is ∞, until nothing changes.
    fn naive_closure(instance: &Instance<i64>, mut domains: Vec<Bitset>) -> Vec<Bitset> {
        let is_infinite_unary = |node: usize, option| {
            let node = instance.node(NodeId::new(node));
            instance.vector(node.costs())[option] == i64::MAX
        };
        let mut changed = true;
        while changed {
            changed = false;
            for (node, domain) in domains.iter_mut().enumerate() {
                for option in domain.clone().iter() {
                    if is_infinite_unary(node, option) {
                        domain.remove(option);
                        changed = true;
                    }
                }
            }
            for edge in instance.edges() {
                let matrix = instance.matrix(edge.matrix());
                let (first, second) = (edge.first().index(), edge.second().index());
                for row in domains[first].clone().iter() {
                    if domains[second].iter().all(|col| matrix.cost(row, col) == i64::MAX) {
                        domains[first].remove(row);
                        changed = true;
                    }
                }
                for col in domains[second].clone().iter() {
                    if domains[first].iter().all(|row| matrix.cost(row, col) == i64::MAX) {
                        domains[second].remove(col);
                        changed = true;
                    }
                }
            }
        }
        domains
    }

    fn domains(graph: &WorkingGraph<'_, i64>) -> Vec<Bitset> {
        (0..graph.node_count())
            .map(|node| graph.domain(NodeId::new(node)).clone())
            .collect()
    }

    /// Checks that `result` wipes out exactly when the closure `expected`
    /// empties a domain, and that the graph's domains are the closure
    /// otherwise.
    fn check_closure(
        graph: &WorkingGraph<'_, i64>,
        result: Result<Propagated, Wipeout>,
        expected: &[Bitset],
    ) -> Result<(), TestCaseError> {
        let is_wiped_out = expected.iter().any(|domain| domain.count() == 0);
        prop_assert_eq!(result.is_err(), is_wiped_out);
        if !is_wiped_out {
            prop_assert_eq!(domains(graph), expected);
        }
        Ok(())
    }

    /// Returns every assignment of `instance` whose cost is finite.
    fn finite_assignments(instance: &Instance<i64>) -> Vec<Vec<usize>> {
        let mut assignments = vec![Vec::new()];
        for node in 0..instance.node_count() {
            let options = instance.domain_size(NodeId::new(node));
            assignments = assignments
                .into_iter()
                .flat_map(|prefix| {
                    (0..options).map(move |option| {
                        let mut assignment = prefix.clone();
                        assignment.push(option);
                        assignment
                    })
                })
                .collect();
        }
        assignments.retain(|assignment| !instance.total_cost(assignment).is_infinite());
        assignments
    }

    /// Checks that every assignment in `finite` keeps all its options live,
    /// and that `result` wipes out only if there is none.
    fn check_soundness(
        graph: &WorkingGraph<'_, i64>,
        result: Result<Propagated, Wipeout>,
        finite: &[Vec<usize>],
    ) -> Result<(), TestCaseError> {
        prop_assert!(result.is_ok() || finite.is_empty());
        for assignment in finite {
            for (node, &option) in assignment.iter().enumerate() {
                prop_assert!(graph.domain(NodeId::new(node)).contains(option));
            }
        }
        Ok(())
    }

    #[test]
    fn hard_propagation_finds_a_wipeout_by_the_caller_on_an_isolated_node() {
        let mut builder = Instance::builder();
        let node = builder.add_node(vec![0_i64]).unwrap();
        let instance = builder.build().unwrap();
        let mut graph = WorkingGraph::new(&instance);
        let mut engine = Engine::new(&graph, HARD);
        let start = graph.mark();
        assert_eq!(
            engine.run(&mut graph, start, Stop::AtFixpoint),
            Ok(Propagated::Fixpoint)
        );

        let before = graph.mark();
        graph.remove_option(node, 0, Reason::Decision);

        assert_eq!(engine.run(&mut graph, before, Stop::AtFixpoint), Err(Wipeout { node }));
    }

    proptest! {
        #![proptest_config(property_config())]

        #[test]
        fn hard_propagation_is_the_arc_consistency_closure(instance in generated(), draw in any::<Draw>()) {
            let mut graph = WorkingGraph::new(&instance);
            let mut engine = Engine::new(&graph, HARD);
            let start = graph.mark();

            let result = engine.run(&mut graph, start, Stop::AtFixpoint);

            check_closure(&graph, result, &naive_closure(&instance, domains(&WorkingGraph::new(&instance))))?;
            if result.is_err() {
                return Ok(());
            }
            let before = (graph.mark(), domains(&graph));
            if let Some((node, option)) = decide(&mut graph, draw) {
                let result = engine.run(&mut graph, before.0, Stop::AtFixpoint);
                let mut decided = before.1;
                decided[node.index()].remove(option);
                check_closure(&graph, result, &naive_closure(&instance, decided))?;
            }
        }

        #[test]
        fn propagation_keeps_every_finite_assignment(
            instance in generated(),
            steps in 0..20_u64,
            draw in any::<Draw>(),
        ) {
            let finite = finite_assignments(&instance);
            for classes in CONFIGURATIONS {
                for stop in [Stop::AtFixpoint, Stop::AfterSteps(steps)] {
                    let mut graph = WorkingGraph::new(&instance);
                    let mut engine = Engine::new(&graph, classes);
                    let start = graph.mark();

                    let result = engine.run(&mut graph, start, stop);

                    check_soundness(&graph, result, &finite)?;
                    if result.is_err() {
                        continue;
                    }
                    let before = graph.mark();
                    if let Some((node, option)) = decide(&mut graph, draw) {
                        let result = engine.run(&mut graph, before, stop);
                        let mut kept = finite.clone();
                        kept.retain(|assignment| assignment[node.index()] != option);
                        check_soundness(&graph, result, &kept)?;
                    }
                }
            }
        }

        #[test]
        fn runs_are_deterministic_and_repeat_after_undo(
            instance in generated(),
            steps in 0..20_u64,
            draw in any::<Draw>(),
        ) {
            for classes in CONFIGURATIONS {
                for stop in [Stop::AtFixpoint, Stop::AfterSteps(steps)] {
                    let mut runs = [WorkingGraph::new(&instance), WorkingGraph::new(&instance)].map(|mut graph| {
                        let mut engine = Engine::new(&graph, classes);
                        let start = graph.mark();
                        let result = engine.run(&mut graph, start, stop);
                        (graph, engine, result)
                    });
                    prop_assert_eq!(&runs[0].0, &runs[1].0);
                    prop_assert_eq!(runs[0].2, runs[1].2);
                    let (graph, engine, result) = &mut runs[0];
                    if result.is_err() {
                        continue;
                    }
                    let before = graph.mark();
                    if decide(graph, draw).is_none() {
                        continue;
                    }
                    let decided = engine.run(graph, before, stop);
                    let propagated = graph.clone();
                    graph.undo_to(before);
                    decide(graph, draw);
                    prop_assert_eq!(engine.run(graph, before, stop), decided);
                    prop_assert_eq!(&*graph, &propagated);
                }
            }
        }
    }
}
