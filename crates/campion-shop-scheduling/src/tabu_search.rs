//! Tabu search with the N5 neighbourhood for J‖Cmax, after Nowicki and
//! Smutnicki's TSAB.
//!
//! ```
//! use campion_core::{Limits, Status, StopReason};
//! use campion_shop_scheduling::tabu_search::{self, Options};
//! use campion_shop_scheduling::{Instance, MachineId, Shop, Visit};
//!
//! let visit = |machine, processing_time| Visit { machine: MachineId::new(machine), processing_time };
//! let mut builder = Instance::builder(Shop::Job, 3);
//! builder.add_job(&[visit(2, 6), visit(0, 6), visit(1, 4)])?; // operations 0, 1, 2
//! builder.add_job(&[visit(2, 5), visit(0, 9), visit(1, 2)])?; // operations 3, 4, 5
//! builder.add_job(&[visit(0, 5), visit(2, 1), visit(1, 1)])?; // operations 6, 7, 8
//! let instance = builder.build()?;
//!
//! // Giffler-Thompson starts at 30. The search reaches 24 in its first
//! // iteration and 23, the optimum, in its fourth.
//! let limits = Limits { time: None, nodes: Some(4) };
//! let run = tabu_search::solve(&instance, Options::default(), limits)?;
//! assert_eq!(run.report.outcome.solution().unwrap().cost(), 23);
//! assert_eq!(run.report.outcome.status(), Status::Feasible);
//! assert_eq!(run.report.outcome.bound(), Some(20));
//! assert_eq!((run.report.statistics.nodes, run.stop), (4, StopReason::NodeLimit));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The search
//!
//! The search starts from the schedule of [`giffler_thompson`] under its
//! default rule, MWKR, and keeps it in a [`DisjunctiveGraph`]. Each iteration
//! takes the N5 moves of the graph's critical path, evaluates each exactly,
//! and makes one of them, even when it lengthens the schedule.
//!
//! N5 swaps two adjacent operations at the end of a critical block: the last
//! two of the first block, the first two of the last block, and the first two
//! and the last two of every other block. A path of one block has no moves,
//! and neither has a block of one operation. Another swap on the path keeps a
//! block's operations together and one of its ends in place, so the path's
//! length still bounds the makespan from below and the swap cannot shorten
//! the schedule.
//!
//! A move is evaluated by making the swap in the graph, reading the makespan,
//! and swapping back. A swap that would close a cycle is no candidate. With
//! positive processing times no N5 swap closes one, but with operations of
//! length zero one can.
//!
//! After a move from a to b, which swaps a with its machine successor b, the
//! reverse swap of b and a is tabu for the next [`Options::tenure`] moves: a
//! list of that many entries drops its oldest when a move adds one. A tabu
//! move is still allowed when its makespan is below the best found so far,
//! which is aspiration. The search makes the allowed move of least makespan,
//! ties to the first in path order. When every candidate is tabu and none
//! aspires, it makes the one whose list entry is oldest.
//!
//! TSAB's back-jump list, which restarts from earlier good schedules, is left
//! out, and so is its cycle detection (*Unverified*).
//!
//! # Budget and outcome
//!
//! One iteration is one node. The search stops when the best makespan meets
//! [`makespan_lower_bound`](crate::makespan_lower_bound), when [`Limits`] or
//! [`Options::max_iterations`] is reached, or when every N5 move closes a
//! cycle. It checks these before each iteration, in that order, so a zero
//! budget returns the Giffler-Thompson schedule.
//! Without a time limit the result depends only on the instance, the options
//! and the node budget.
//!
//! The best schedule is optimal when it meets the bound, and is otherwise
//! feasible with the bound. An empty neighbourhood at the evaluator's
//! critical path implies that the makespan meets the bound: one block lies on
//! one machine, and blocks of one operation each follow one job's route. A
//! neighbourhood emptied by cycles proves nothing.

use std::collections::VecDeque;
use std::time::Instant;

use campion_core::{Limits, Report, Statistics, StopReason};

use crate::class::ClassError;
use crate::disjunctive_graph::DisjunctiveGraph;
use crate::giffler_thompson::{self, Rule, Schedule};
use crate::model::{Instance, MachineId, OperationId, Selection};

#[cfg(test)]
mod tests;

/// The settings of [`solve`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// The number of moves for which a move's reverse stays tabu. Zero makes
    /// no move tabu.
    pub tenure: usize,
    /// The most iterations. The search stops at this or at
    /// [`Limits::nodes`], whichever comes first.
    pub max_iterations: u64,
}

impl Default for Options {
    /// A tenure of 8 and at most 10,000 iterations.
    fn default() -> Self {
        Self {
            tenure: 8,
            max_iterations: 10_000,
        }
    }
}

/// What [`solve`] returns.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// The best selection found, with the lower bound when it is not proven
    /// optimal. The node count is the number of iterations.
    pub report: Report<i64, Selection>,
    /// Why the search ended. [`StopReason::NodeLimit`] covers both
    /// [`Limits::nodes`] and [`Options::max_iterations`].
    /// [`StopReason::Completed`] covers a schedule that meets the bound and a
    /// neighbourhood whose every move closes a cycle.
    pub stop: StopReason,
}

/// Improves the Giffler-Thompson schedule of a flow or job shop by tabu
/// search, as [the module](self) describes.
///
/// Returns a [`ClassError`] for an open shop.
pub fn solve(instance: &Instance, options: Options, limits: Limits) -> Result<Run, ClassError> {
    let start = Instant::now();
    let schedule = giffler_thompson::solve(instance, Rule::default())?;
    let mut search = Search::new(
        instance,
        schedule.selection.machine_orders,
        schedule.lower_bound,
        options,
    );
    let stop = search.run(limits, start);
    let statistics = Statistics {
        nodes: search.iterations,
        elapsed: start.elapsed(),
    };
    Ok(Run {
        report: Report {
            outcome: search.best.into_outcome(),
            statistics,
        },
        stop,
    })
}

/// The state of one search.
struct Search {
    /// The current schedule.
    graph: DisjunctiveGraph,
    /// The best schedule found, which carries the lower bound.
    best: Schedule,
    tabu: TabuList,
    max_iterations: u64,
    iterations: u64,
    /// Scratch: the N5 moves of the current schedule.
    moves: Vec<Swap>,
    /// Scratch: the moves that close no cycle, with their makespans.
    candidates: Vec<Candidate>,
}

impl Search {
    /// Starts from `machine_orders`, which must be complete and acyclic.
    fn new(instance: &Instance, machine_orders: Vec<Vec<OperationId>>, lower_bound: i64, options: Options) -> Self {
        let mut graph = DisjunctiveGraph::new();
        graph
            .evaluate(instance, &machine_orders)
            .expect("the starting orders are complete and acyclic");
        let best = Schedule {
            makespan: graph.makespan(),
            selection: Selection {
                machine_orders,
                job_orders: None,
            },
            lower_bound,
        };
        Self {
            graph,
            best,
            tabu: TabuList::new(options.tenure),
            max_iterations: options.max_iterations,
            iterations: 0,
            moves: Vec::new(),
            candidates: Vec::new(),
        }
    }

    /// Iterates until a stopping rule of the module applies, and returns why.
    fn run(&mut self, limits: Limits, start: Instant) -> StopReason {
        loop {
            if self.best.makespan == self.best.lower_bound {
                return StopReason::Completed;
            }
            let statistics = Statistics {
                nodes: self.iterations,
                elapsed: start.elapsed(),
            };
            if let Some(stop) = limits.reached_by(&statistics) {
                return stop;
            }
            if self.iterations >= self.max_iterations {
                return StopReason::NodeLimit;
            }
            if self.iterate().is_none() {
                return StopReason::Completed;
            }
            self.iterations += 1;
        }
    }

    /// Makes the move that the tabu rules choose from the N5 moves, records
    /// the schedule if it is the best so far, and returns the move, or `None`
    /// if every move closes a cycle.
    fn iterate(&mut self) -> Option<Swap> {
        collect_n5_moves(&self.graph, &mut self.moves);
        self.evaluate_moves();
        let chosen = choose(&self.candidates, self.best.makespan, &self.tabu)?;
        self.graph
            .swap(chosen.first, chosen.second)
            .expect("the trial accepted this swap");
        self.tabu.forbid(chosen.reversed());
        if self.graph.makespan() < self.best.makespan {
            self.record_best();
        }
        Some(chosen)
    }

    /// Fills `candidates` with each move that closes no cycle, its makespan
    /// and whether it is tabu, leaving the graph as it was.
    fn evaluate_moves(&mut self) {
        self.candidates.clear();
        for &swap in &self.moves {
            if self.graph.swap(swap.first, swap.second).is_err() {
                continue;
            }
            let makespan = self.graph.makespan();
            self.graph
                .swap(swap.second, swap.first)
                .expect("restoring the orders before an accepted swap closes no cycle");
            self.candidates.push(Candidate {
                swap,
                makespan,
                is_tabu: self.tabu.contains(swap),
            });
        }
    }

    /// Copies the graph's orders and makespan into `best`, reusing its
    /// vectors.
    fn record_best(&mut self) {
        self.best.makespan = self.graph.makespan();
        for (machine, order) in self.best.selection.machine_orders.iter_mut().enumerate() {
            order.clear();
            order.extend(self.graph.machine_order(MachineId::new(machine)));
        }
    }
}

/// Collects the N5 moves of the graph's critical blocks into `moves`, in path
/// order and without repeats.
fn collect_n5_moves(graph: &DisjunctiveGraph, moves: &mut Vec<Swap>) {
    moves.clear();
    let blocks = graph.critical_blocks();
    let Some(last) = blocks.len().checked_sub(1) else {
        return;
    };
    for (index, block) in blocks.enumerate() {
        let length = block.len();
        if length < 2 {
            continue;
        }
        let first_pair = Swap {
            first: block[0],
            second: block[1],
        };
        let last_pair = Swap {
            first: block[length - 2],
            second: block[length - 1],
        };
        if index > 0 {
            moves.push(first_pair);
        }
        // In a block of two the last pair is the first pair.
        if index < last && (index == 0 || last_pair != first_pair) {
            moves.push(last_pair);
        }
    }
}

/// Returns the allowed candidate of least makespan, ties to the first, where
/// a candidate is allowed if it is not tabu or its makespan is below
/// `best_makespan`. Without an allowed one it returns the candidate whose
/// tabu entry is oldest, and without candidates `None`.
fn choose(candidates: &[Candidate], best_makespan: i64, tabu: &TabuList) -> Option<Swap> {
    let allowed = candidates
        .iter()
        .filter(|candidate| !candidate.is_tabu || candidate.makespan < best_makespan)
        .min_by_key(|candidate| candidate.makespan);
    // Distinct candidates have distinct entries, so the oldest is unique.
    let oldest = || {
        candidates.iter().min_by_key(|candidate| {
            tabu.position(candidate.swap)
                .expect("a candidate that is not allowed is tabu")
        })
    };
    allowed.or_else(oldest).map(|candidate| candidate.swap)
}

/// An exchange of `first` and its direct machine successor `second`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Swap {
    first: OperationId,
    second: OperationId,
}

impl Swap {
    /// The swap that undoes this one.
    fn reversed(self) -> Self {
        Self {
            first: self.second,
            second: self.first,
        }
    }
}

/// An N5 move that closes no cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Candidate {
    swap: Swap,
    /// The makespan after the swap.
    makespan: i64,
    is_tabu: bool,
}

/// The swaps that are tabu, oldest first.
struct TabuList {
    entries: VecDeque<Swap>,
    tenure: usize,
}

impl TabuList {
    fn new(tenure: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            tenure,
        }
    }

    /// Makes `swap` tabu, dropping the oldest entry if the list is full.
    fn forbid(&mut self, swap: Swap) {
        if self.tenure == 0 {
            return;
        }
        if self.entries.len() == self.tenure {
            self.entries.pop_front();
        }
        self.entries.push_back(swap);
    }

    fn contains(&self, swap: Swap) -> bool {
        self.entries.contains(&swap)
    }

    /// Returns the position of `swap`'s oldest entry, counting from the
    /// list's oldest, or `None` if it is not tabu.
    fn position(&self, swap: Swap) -> Option<usize> {
        self.entries.iter().position(|&entry| entry == swap)
    }
}
