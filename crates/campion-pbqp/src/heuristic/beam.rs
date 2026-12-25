//! Beam RN: a beam of early-decision RN runs, `pbqp.rn_beam`.
//!
//! Each entry of the beam is an early-decision RN run with LLVM's selection
//! rule, as `pbqp.rn_early_llvm` makes it. A layer is one RN step:
//!
//! 1. Every entry applies R0, RE, RI, RII and RM until none applies. An entry
//!    with no node left backpropagates its assignment, and one whose domain
//!    empties is dropped.
//! 2. Every other entry picks its own node by LLVM's rule on its own reduced
//!    graph, and each live option a of that node with a finite unary cost
//!    makes a child.
//! 3. The beam keeps the [`width`](Config::width) children of least key
//!    g + s(a). Ties go to the child whose parent ranked first, then to the
//!    lower s(a), since adding g can round distinct scores to one f64 key,
//!    and then to the lower option. The children's order ranks them in the
//!    next layer. Each kept child decides a early at its node, as early RN does.
//!
//! s(a) = c̃(a) + Σ_b min_o (C̃(a, o) + c̃_b(o)) is the score by which early RN
//! chooses its option, over the node's live edges, and g is the sum of
//! c̃(aₜ) over the entry's earlier decisions, each read when it was made. The
//! key is a heuristic estimate, not a bound. Since one entry's children share
//! g, width 1 keeps the option that early RN chooses, and then reproduces
//! `pbqp.rn_early_llvm` exactly.
//!
//! Each kept child gets a working graph of its own by cloning: a fork of its
//! parent's graph and engine, or, for the last kept child of a parent, the
//! parent's own graph. A forked engine propagates as its parent's would,
//! so the result does not depend on which child forks.
//!
//! The result is the cheapest assignment by the original tables, the first
//! one found on a tie. Dropping a child because the beam is full proves
//! nothing, so the status is that of [`heuristic::solve`](super::solve): the
//! reductions alone give [`Optimal`](campion_core::Outcome::Optimal) or
//! [`Infeasible`](campion_core::Outcome::Infeasible), and after an RN step
//! the result is [`Feasible`](campion_core::Outcome::Feasible), or
//! [`Unknown`](campion_core::Outcome::Unknown) if no entry reached a finite
//! cost, with the root bound of early RN: c₀ before the first RN step, which
//! every entry shares.
//!
//! Beam RN differs from CABS, which assigns along a fixed order without
//! reductions and drops dominated states by boundary keys: it reduces, lets
//! each entry choose its node, merges no entries and proves nothing.
//!
//! ```
//! use std::num::NonZeroUsize;
//!
//! use campion_pbqp::Instance;
//! use campion_pbqp::heuristic::beam::{self, Config};
//!
//! let mut builder = Instance::<i64>::builder();
//! let first = builder.add_node(vec![0, 3])?;
//! let second = builder.add_node(vec![2, 0])?;
//! let matrix = builder.add_matrix(2, 2, vec![0, 5, 5, 0])?;
//! builder.add_edge(first, second, matrix)?;
//! let instance = builder.build()?;
//!
//! let config = Config { width: NonZeroUsize::new(4).unwrap() };
//! let report = beam::solve(&instance, config);
//! assert_eq!(report.outcome.solution().unwrap().assignment(), &[0, 0]);
//! # Ok::<(), campion_pbqp::BuildError>(())
//! ```

use std::num::NonZeroUsize;
use std::time::Instant;

use campion_core::{Cost, Report, Statistics};

use super::selection::LlvmRule;
use super::{Run, backpropagated, decide_early_as, early_scores, reduce_and_select};
use crate::model::{Assignment, Instance, NodeId};
use crate::propagation::{Classes, Engine, Wipeout};
use crate::search::Control;
use crate::working::{DecisionId, NoObserver, WorkerId, WorkingGraph};

/// The registry id of beam RN.
pub const ID: &str = "pbqp.rn_beam";

/// A configuration of [`solve`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    /// The most entries the beam keeps after each RN step.
    pub width: NonZeroUsize,
}

impl Default for Config {
    /// A width of 16.
    fn default() -> Self {
        Self {
            width: NonZeroUsize::new(16).expect("16 is not zero"),
        }
    }
}

/// Finds a solution of `instance` with beam RN under `config`.
///
/// The solution's cost is the sum over the original tables, as for
/// [`heuristic::solve`](super::solve), whose statuses it reports. The
/// statistics count each RN step of each entry as one search node, so width
/// 1 counts what early RN counts.
pub fn solve<C: Cost>(instance: &Instance<C>, config: Config) -> Report<C, Assignment> {
    let start = Instant::now();
    let run = run_until(instance, config.width, None).expect("beam RN without a stop runs to its end");
    let outcome = run.outcome(instance);
    let statistics = Statistics {
        nodes: run.rn_steps,
        elapsed: start.elapsed(),
    };
    Report { outcome, statistics }
}

/// Runs beam RN on `instance` with `width`, layer by layer, until no entry
/// is left. Asks `stop`, if any, before each entry's reductions whether to go
/// on, and returns `None` once it must stop. Between two looks the run
/// reduces one entry, or decides one layer's children, at most `width` of
/// them.
pub(crate) fn run_until<C: Cost>(
    instance: &Instance<C>,
    width: NonZeroUsize,
    stop: Option<&Control>,
) -> Option<Run<C>> {
    let mut graph = WorkingGraph::new(instance);
    let engine = Engine::new(&mut graph, Classes::HEURISTIC);
    let mut beam = vec![Entry {
        graph,
        engine,
        decided_cost: C::ZERO,
        depth: 0,
    }];
    let mut reached = Reached::default();
    let mut root_bound = None;
    let mut rn_steps = 0;
    while !beam.is_empty() {
        let mut open = Vec::new();
        for mut entry in beam {
            if stop.is_some_and(Control::must_stop) {
                return None;
            }
            let selected = reduce_and_select(&mut entry.graph, &mut entry.engine, &LlvmRule);
            if entry.depth == 0 && matches!(selected, Ok(Some(_))) {
                root_bound = Some(entry.graph.constant());
            }
            match selected {
                Err(wipeout) => reached.wipeout = Some(wipeout),
                Ok(None) => reached.offer(instance, backpropagated(&entry.graph)),
                Ok(Some(node)) if early_scores(&entry.graph, node).next().is_none() => {
                    // Early RN takes this step and empties the node's domain.
                    rn_steps += 1;
                    reached.wipeout = Some(Wipeout { node });
                }
                Ok(Some(node)) => open.push(Open { entry, node }),
            }
        }
        let children = kept_children(&open, width);
        rn_steps += children.len() as u64;
        beam = decide_children(open, &children, &mut reached);
    }
    Some(Run {
        assignment: reached.into_assignment(),
        root_bound,
        rn_steps,
    })
}

/// One early-decision RN run of the beam.
struct Entry<'a, C> {
    graph: WorkingGraph<'a, C>,
    /// The engine that reduces `graph`.
    engine: Engine<C>,
    /// g, the sum of c̃(a) over the entry's RN decisions, each read when it
    /// was made.
    decided_cost: C,
    /// How many RN decisions the entry has made.
    depth: u64,
}

impl<C: Cost> Entry<'_, C> {
    /// Returns an independent copy of the entry, whose engine propagates as
    /// this one's would.
    fn fork(&self) -> Self {
        let graph = self.graph.fork(WorkerId::default(), NoObserver);
        let engine = self.engine.fork(&self.graph, &graph);
        Self {
            graph,
            engine,
            decided_cost: self.decided_cost.clone(),
            depth: self.depth,
        }
    }
}

/// A reduced entry with a node left to decide.
struct Open<'a, C> {
    entry: Entry<'a, C>,
    /// The node that LLVM's rule picks in the entry's graph.
    node: NodeId,
}

impl<'a, C: Cost> Open<'a, C> {
    /// Decides `option` early at the entry's node and returns the child entry.
    ///
    /// Returns a [`Wipeout`] if the decision empties a domain.
    fn decide(self, option: usize) -> Result<Entry<'a, C>, Wipeout> {
        let Self { mut entry, node } = self;
        entry.decided_cost = entry.decided_cost.plus(entry.graph.unary_cost(node, option));
        entry.depth += 1;
        decide_early_as(&mut entry.graph, node, option, DecisionId::new(entry.depth))?;
        Ok(entry)
    }
}

/// A child of an open entry: deciding `option` at its node.
struct Child<C> {
    /// g + s(`option`).
    key: C,
    /// The rank of the open entry among the open entries of its layer.
    parent: usize,
    /// s(`option`), which breaks a tie between siblings whose keys round to
    /// the same f64 value.
    score: C,
    option: usize,
}

/// Returns the children that the beam keeps: the `width` of least key, ties
/// to the parent of lower rank, then the lower score and then the lower
/// option.
fn kept_children<C: Cost>(open: &[Open<'_, C>], width: NonZeroUsize) -> Vec<Child<C>> {
    let mut children: Vec<Child<C>> = open
        .iter()
        .enumerate()
        .flat_map(|(parent, open)| {
            early_scores(&open.entry.graph, open.node).map(move |(option, score)| Child {
                key: open.entry.decided_cost.clone().plus(score.clone()),
                parent,
                score,
                option,
            })
        })
        .collect();
    // The children are listed by parent and then option, so a stable sort
    // leaves equal keys, parents and scores in option order.
    let order = |first: &C, second: &C| first.partial_cmp(second).expect("valid costs are totally ordered");
    children.sort_by(|first, second| {
        order(&first.key, &second.key)
            .then(first.parent.cmp(&second.parent))
            .then_with(|| order(&first.score, &second.score))
    });
    children.truncate(width.get());
    children
}

/// Decides each child in a working graph of its own and returns the entries
/// that do not wipe out, in the children's order, as the next beam. Each child
/// forks its parent, except the last child of each parent, which takes it.
fn decide_children<'a, C: Cost>(
    open: Vec<Open<'a, C>>,
    children: &[Child<C>],
    reached: &mut Reached<C>,
) -> Vec<Entry<'a, C>> {
    let mut last_child = vec![None; open.len()];
    for (index, child) in children.iter().enumerate() {
        last_child[child.parent] = Some(index);
    }
    let mut parents: Vec<Option<Open<'a, C>>> = open.into_iter().map(Some).collect();
    let mut beam = Vec::with_capacity(children.len());
    for (index, child) in children.iter().enumerate() {
        let parent = &mut parents[child.parent];
        let open = if last_child[child.parent] == Some(index) {
            parent.take().expect("a parent is taken by its last child only")
        } else {
            let open = parent.as_ref().expect("a parent stays until its last child");
            Open {
                entry: open.entry.fork(),
                node: open.node,
            }
        };
        match open.decide(child.option) {
            Ok(entry) => beam.push(entry),
            Err(wipeout) => reached.wipeout = Some(wipeout),
        }
    }
    beam
}

/// What the beam's entries reached: the cheapest backpropagated assignment,
/// the first on a tie, whatever its cost, and the latest wipeout.
struct Reached<C> {
    cheapest: Option<(C, Assignment)>,
    wipeout: Option<Wipeout>,
}

impl<C> Default for Reached<C> {
    fn default() -> Self {
        Self {
            cheapest: None,
            wipeout: None,
        }
    }
}

impl<C: Cost> Reached<C> {
    /// Keeps `assignment` if it costs less than every assignment so far.
    fn offer(&mut self, instance: &Instance<C>, assignment: Assignment) {
        let cost = instance.total_cost(&assignment);
        if self.cheapest.as_ref().is_none_or(|(least, _)| cost < *least) {
            self.cheapest = Some((cost, assignment));
        }
    }

    /// Returns the cheapest assignment, or the latest wipeout if no entry
    /// reached an assignment.
    fn into_assignment(self) -> Result<Assignment, Wipeout> {
        match self.cheapest {
            Some((_, assignment)) => Ok(assignment),
            None => Err(self
                .wipeout
                .expect("the last entries of a beam without assignments wiped out")),
        }
    }
}
