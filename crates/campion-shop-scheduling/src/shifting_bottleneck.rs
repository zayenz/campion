//! Shifting bottleneck for J‖Cmax, which sequences one machine at a time with
//! Carlier's algorithm.
//!
//! ```
//! use campion_core::{Limits, Solution, SolutionChecker, Status, StopReason};
//! use campion_shop_scheduling::shifting_bottleneck;
//! use campion_shop_scheduling::{Instance, MachineId, OperationId, Shop, Visit};
//!
//! let visit = |machine, processing_time| Visit { machine: MachineId::new(machine), processing_time };
//! let mut builder = Instance::builder(Shop::Job, 3);
//! builder.add_job(&[visit(0, 1), visit(2, 2), visit(1, 2)])?; // operations 0, 1, 2
//! builder.add_job(&[visit(2, 3), visit(0, 4), visit(1, 2)])?; // operations 3, 4, 5
//! builder.add_job(&[visit(2, 4), visit(0, 5), visit(1, 3)])?; // operations 6, 7, 8
//! let instance = builder.build()?;
//!
//! // Giffler and Thompson's schedule takes 16. Machine 0 alone needs 15, which
//! // the sequenced machines meet.
//! let run = shifting_bottleneck::solve(&instance, Limits::default())?;
//! assert_eq!(run.stop, StopReason::Completed);
//! assert_eq!(run.report.outcome.status(), Status::Optimal);
//! let solution = run.report.outcome.solution().unwrap();
//! assert_eq!(solution.cost(), 15);
//! assert_eq!(instance.check(solution), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The procedure
//!
//! [`solve`] takes Giffler and Thompson's schedule under the MWKR rule as its
//! incumbent. Unless that schedule meets
//! [`makespan_lower_bound`](crate::makespan_lower_bound), it gives the machines
//! orders one at a time, after Adams, Balas and Zawack (Management Science
//! 34(3), 1988). Each bottleneck step:
//!
//! 1. solves the one-machine problem 1|rj,qj|Cmax of each machine without an
//!    order, in machine id order, with Carlier's branch and bound from
//!    `campion-machine-scheduling`. A job is one of the machine's operations,
//!    with its head and tail in the [`DisjunctiveGraph`] of the orders chosen
//!    so far;
//! 2. takes as the bottleneck the machine of largest one-machine makespan,
//!    ties to the lowest machine id, and gives it Carlier's sequence;
//! 3. reoptimises once at least two machines have orders. A cycle visits the
//!    ordered machines in the order they got them, solves each one's problem
//!    again with its own order removed, and keeps the new sequence unless it
//!    lengthens the selection. Reoptimisation stops after
//!    [`MAX_REOPTIMISATION_CYCLES`] cycles, or after a cycle that leaves the
//!    makespan where it started.
//!
//! A machine without operations needs no order and takes no step. Once every
//! machine has an order, the selection replaces the incumbent if it is
//! shorter. [`Run::steps`] records each step.
//!
//! # Cycles
//!
//! The one-machine problems keep heads and tails but not the paths between a
//! machine's operations through other machines, so a sequence can close a
//! cycle in the selection. The graph evaluates every order it is given and
//! reports the cycle:
//!
//! - a bottleneck whose sequence closes a cycle takes its order from the
//!   incumbent instead; if that also closes one, the attempt is abandoned and
//!   the incumbent returned;
//! - a reoptimised machine whose new sequence closes a cycle keeps its
//!   previous order.
//!
//! So every selection the procedure holds is acyclic.
//!
//! # Lower bound and outcome
//!
//! Before the first bottleneck is accepted the graph holds only job arcs, so
//! every schedule of the shop, restricted to one machine, is a schedule of
//! that machine's one-machine problem. The first step's one-machine bounds
//! therefore bound the shop's makespan, and the reported bound is the largest
//! of them and [`makespan_lower_bound`](crate::makespan_lower_bound). When it
//! meets the incumbent, the run stops before the first bottleneck is
//! accepted. The outcome is optimal when the makespan meets the bound and
//! feasible with the bound otherwise.
//!
//! # Limits
//!
//! A node is one node of Carlier's branch and bound, summed over every
//! one-machine solve. Each solve gets what is left of the limits, and the run
//! stops before a solve when nothing is left, or after a solve that the limits
//! cut short, whose sequence it does not use. A zero node budget returns the
//! incumbent with no nodes. Without a time limit a run repeats exactly.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::mem;
use std::ops::ControlFlow::{self, Break, Continue};
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, Statistics, StopReason};
use campion_machine_scheduling::unary::CarlierWorkspace;

use crate::class::{ClassError, refuse_open_shop};
use crate::disjunctive_graph::{CycleError, DisjunctiveGraph, EvaluationError};
use crate::giffler_thompson::{self, Rule, Schedule};
use crate::model::{Instance, MachineId, OperationId, Selection};

/// The most reoptimisation cycles after each bottleneck step.
pub const MAX_REOPTIMISATION_CYCLES: usize = 3;

/// What [`solve`] returns.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// The best selection, with the lower bound when it is not proven
    /// optimal. The node count is the number of Carlier nodes.
    pub report: Report<i64, Selection>,
    /// Why the run ended. [`StopReason::Completed`] covers a run that
    /// sequenced every machine, one that proved the incumbent optimal and one
    /// that abandoned its attempt.
    pub stop: StopReason,
    /// The steps in the order the run took them.
    pub steps: Vec<Step>,
}

/// One step of a run. `makespan` is the makespan of the selection after the
/// step, in which machines without an order are unsequenced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The machine was the bottleneck: its one-machine makespan was the
    /// largest of the machines without an order.
    Bottleneck {
        machine: MachineId,
        one_machine_makespan: i64,
        order: BottleneckOrder,
        makespan: i64,
    },
    /// The machine's one-machine problem was solved again, with its own order
    /// removed, in reoptimisation cycle `cycle`, counted from 1.
    Reoptimisation {
        machine: MachineId,
        cycle: usize,
        one_machine_makespan: i64,
        order: ReoptimisedOrder,
        makespan: i64,
    },
}

/// The order a bottleneck got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BottleneckOrder {
    /// Carlier's sequence.
    Carlier,
    /// The incumbent's order, because Carlier's sequence closed a cycle.
    GifflerThompson,
    /// None: both orders closed a cycle, and the run ended with the
    /// incumbent.
    Abandoned,
}

/// The order a reoptimised machine kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReoptimisedOrder {
    /// Carlier's new sequence, which did not lengthen the selection.
    Carlier,
    /// The previous order, because the new sequence closed a cycle.
    KeptOnCycle,
    /// The previous order, because the new sequence lengthened the selection.
    KeptOnLonger,
}

/// Runs shifting bottleneck on a flow or job shop within `limits`, as [the
/// module](self) describes. A flow shop is a job shop whose routes all follow
/// machine id order.
///
/// Returns [`SolveError::OutsideClass`] for an open shop, and
/// [`SolveError::TimeRange`] when the sum of all processing times is above
/// `i64::MAX / 12`, which keeps every one-machine problem within the range
/// that Carlier's algorithm takes.
pub fn solve(instance: &Instance, limits: Limits) -> Result<Run, SolveError> {
    let start = Instant::now();
    refuse_open_shop(instance)?;
    refuse_out_of_range(instance)?;
    let incumbent = giffler_thompson::solve(instance, Rule::Mwkr)?;

    let mut search = Search::new(instance, &incumbent, limits, start);
    let stop = search.run();
    let complete_makespan = search.complete_makespan();
    let Search {
        orders,
        lower_bound,
        mut statistics,
        steps,
        ..
    } = search;

    let (machine_orders, makespan) = match complete_makespan {
        Some(makespan) if makespan < incumbent.makespan => (orders, makespan),
        _ => (incumbent.selection.machine_orders, incumbent.makespan),
    };
    let selection = Selection {
        machine_orders,
        job_orders: None,
    };
    statistics.elapsed = start.elapsed();
    Ok(Run {
        report: Report {
            outcome: outcome(selection, makespan, lower_bound),
            statistics,
        },
        stop,
        steps,
    })
}

/// The reason [`solve`] refused an instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolveError {
    /// The instance is an open shop, not J‖Cmax.
    OutsideClass(ClassError),
    /// The processing times sum to more than `i64::MAX / 12`, so a
    /// one-machine problem could leave the range of Carlier's algorithm.
    TimeRange,
}

impl From<ClassError> for SolveError {
    fn from(error: ClassError) -> Self {
        Self::OutsideClass(error)
    }
}

impl Display for SolveError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutsideClass(error) => error.fmt(formatter),
            Self::TimeRange => write!(
                formatter,
                "the total processing time is too large for the one-machine searches to stay in range"
            ),
        }
    }
}

impl Error for SolveError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::OutsideClass(error) => Some(error),
            Self::TimeRange => None,
        }
    }
}

/// Refuses an instance whose processing times sum to more than
/// `i64::MAX / 12`. Every head and tail of an acyclic selection is at most
/// that sum P, and so is a machine's work, so Carlier's range check
/// 4·(max |r| + max |q| + Σp) ≤ 12P ≤ `i64::MAX` holds on every machine.
fn refuse_out_of_range(instance: &Instance) -> Result<(), SolveError> {
    // The builder keeps the sum below i64::MAX.
    let total: i64 = instance
        .operations
        .iter()
        .map(|operation| operation.processing_time)
        .sum();
    if total > i64::MAX / 12 {
        return Err(SolveError::TimeRange);
    }
    Ok(())
}

/// Returns the schedule as an outcome: optimal when its makespan meets the
/// lower bound, which proves it, and feasible with the bound otherwise.
fn outcome(selection: Selection, makespan: i64, lower_bound: i64) -> Outcome<i64, Selection> {
    let solution = Solution::new(selection, makespan).expect("a makespan is finite");
    if makespan == lower_bound {
        Outcome::Optimal { solution, witness: () }
    } else {
        Outcome::Feasible {
            solution,
            bound: Some(lower_bound.into()),
        }
    }
}

/// A machine and its one-machine makespan, as a bottleneck step compares
/// them.
#[derive(Debug, Clone, Copy)]
struct Bottleneck {
    machine: MachineId,
    one_machine_makespan: i64,
}

/// The state of a run.
///
/// Between steps, `graph` holds the evaluation of `orders`, which are
/// acyclic. A step that tries an order evaluates the graph with it, and when
/// the order closes a cycle, which leaves the graph empty, it restores an
/// acyclic order and evaluates again.
struct Search<'a> {
    instance: &'a Instance,
    /// The incumbent, which gives the fallback orders.
    incumbent: &'a Schedule,
    limits: Limits,
    start: Instant,
    statistics: Statistics,
    graph: DisjunctiveGraph,
    carlier: CarlierWorkspace,
    /// Each machine's operations in id order. Job j of a machine's one-machine
    /// problem is its j-th operation.
    machine_operations: Vec<Vec<OperationId>>,
    /// One order per machine, empty while the machine has none.
    orders: Vec<Vec<OperationId>>,
    /// The machines with operations but no order, in id order.
    pending: Vec<MachineId>,
    /// The machines with an order, in the order they got it.
    sequenced: Vec<MachineId>,
    lower_bound: i64,
    steps: Vec<Step>,
    // Scratch: the one-machine problem of the machine being solved.
    heads: Vec<i64>,
    processing_times: Vec<i64>,
    tails: Vec<i64>,
    /// Scratch: Carlier's sequence of the machine being placed, as its
    /// operations. Trying it swaps it with the machine's order, so this
    /// buffer then holds the order it replaced.
    candidate: Vec<OperationId>,
}

impl<'a> Search<'a> {
    fn new(instance: &'a Instance, incumbent: &'a Schedule, limits: Limits, start: Instant) -> Self {
        let machine_count = instance.machine_count();
        let mut machine_operations = vec![Vec::new(); machine_count];
        for (index, operation) in instance.operations.iter().enumerate() {
            machine_operations[operation.machine.index()].push(OperationId::new(index));
        }
        let pending = (0..machine_count)
            .filter(|&machine| !machine_operations[machine].is_empty())
            .map(MachineId::new)
            .collect();
        let mut search = Self {
            instance,
            incumbent,
            limits,
            start,
            statistics: Statistics::default(),
            graph: DisjunctiveGraph::new(),
            carlier: CarlierWorkspace::new(),
            machine_operations,
            orders: vec![Vec::new(); machine_count],
            pending,
            sequenced: Vec::new(),
            lower_bound: incumbent.lower_bound,
            steps: Vec::new(),
            heads: Vec::new(),
            processing_times: Vec::new(),
            tails: Vec::new(),
            candidate: Vec::new(),
        };
        search.evaluate().expect("the routes alone form no cycle");
        search
    }

    /// Runs the procedure and returns why it ended.
    fn run(&mut self) -> StopReason {
        match self.sequence_machines() {
            Continue(()) => StopReason::Completed,
            Break(stop) => stop,
        }
    }

    /// Gives every pending machine an order, one bottleneck at a time, and
    /// reoptimises after each. Breaks with [`StopReason::Completed`] when the
    /// lower bound proves the incumbent optimal or an attempt is abandoned,
    /// and with the limit's reason when a limit is reached.
    fn sequence_machines(&mut self) -> ControlFlow<StopReason> {
        if self.is_incumbent_proven() {
            return Break(StopReason::Completed);
        }
        while !self.pending.is_empty() {
            let bottleneck = self.find_bottleneck()?;
            // The first step's one-machine bounds may have raised the bound.
            if self.is_incumbent_proven() {
                return Break(StopReason::Completed);
            }
            self.add_bottleneck(bottleneck)?;
            if self.sequenced.len() >= 2 {
                self.reoptimise()?;
            }
        }
        Continue(())
    }

    fn is_incumbent_proven(&self) -> bool {
        self.lower_bound == self.incumbent.makespan
    }

    /// Solves each pending machine's one-machine problem and returns the
    /// bottleneck, the machine of largest one-machine makespan, ties to the
    /// lowest id, with its sequence in `candidate`.
    fn find_bottleneck(&mut self) -> ControlFlow<StopReason, Bottleneck> {
        let mut bottleneck: Option<Bottleneck> = None;
        for position in 0..self.pending.len() {
            let machine = self.pending[position];
            let one_machine_makespan = self.solve_machine(machine)?;
            if bottleneck.is_none_or(|best| one_machine_makespan > best.one_machine_makespan) {
                bottleneck = Some(Bottleneck {
                    machine,
                    one_machine_makespan,
                });
                self.save_sequence(machine);
            }
        }
        Continue(bottleneck.expect("a machine is pending"))
    }

    /// Gives the bottleneck the sequence in `candidate`, or the incumbent's
    /// order if that closes a cycle. Breaks with [`StopReason::Completed`]
    /// when both close one, which abandons the attempt.
    fn add_bottleneck(&mut self, bottleneck: Bottleneck) -> ControlFlow<StopReason> {
        let Bottleneck {
            machine,
            one_machine_makespan,
        } = bottleneck;
        let index = machine.index();
        mem::swap(&mut self.orders[index], &mut self.candidate);
        let order = if self.evaluate().is_ok() {
            BottleneckOrder::Carlier
        } else {
            self.orders[index].clone_from(&self.incumbent.selection.machine_orders[index]);
            if self.evaluate().is_ok() {
                BottleneckOrder::GifflerThompson
            } else {
                self.orders[index].clear();
                self.evaluate().expect("the orders before the step were acyclic");
                BottleneckOrder::Abandoned
            }
        };
        self.steps.push(Step::Bottleneck {
            machine,
            one_machine_makespan,
            order,
            makespan: self.graph.makespan(),
        });
        if order == BottleneckOrder::Abandoned {
            return Break(StopReason::Completed);
        }
        self.pending.retain(|&pending| pending != machine);
        self.sequenced.push(machine);
        Continue(())
    }

    /// Runs up to [`MAX_REOPTIMISATION_CYCLES`] cycles over the sequenced
    /// machines, stopping after a cycle that does not shorten the selection.
    fn reoptimise(&mut self) -> ControlFlow<StopReason> {
        for cycle in 1..=MAX_REOPTIMISATION_CYCLES {
            let makespan = self.graph.makespan();
            for position in 0..self.sequenced.len() {
                self.reoptimise_machine(self.sequenced[position], cycle)?;
            }
            if self.graph.makespan() >= makespan {
                break;
            }
        }
        Continue(())
    }

    /// Solves the machine's one-machine problem again with its own order
    /// removed, and takes the new sequence unless it closes a cycle or
    /// lengthens the selection.
    fn reoptimise_machine(&mut self, machine: MachineId, cycle: usize) -> ControlFlow<StopReason> {
        let index = machine.index();
        let makespan = self.graph.makespan();
        // The order goes back before the solve, so a limit that stops the run
        // there leaves the orders complete and acyclic.
        let order = mem::take(&mut self.orders[index]);
        self.evaluate().expect("removing an order closes no cycle");
        self.orders[index] = order;
        let one_machine_makespan = self.solve_machine(machine)?;
        self.save_sequence(machine);

        // `candidate` now holds the previous order.
        mem::swap(&mut self.orders[index], &mut self.candidate);
        let order = match self.evaluate() {
            Err(CycleError) => ReoptimisedOrder::KeptOnCycle,
            Ok(()) if self.graph.makespan() > makespan => ReoptimisedOrder::KeptOnLonger,
            Ok(()) => ReoptimisedOrder::Carlier,
        };
        if order != ReoptimisedOrder::Carlier {
            mem::swap(&mut self.orders[index], &mut self.candidate);
            self.evaluate().expect("the previous orders were acyclic");
        }
        self.steps.push(Step::Reoptimisation {
            machine,
            cycle,
            one_machine_makespan,
            order,
            makespan: self.graph.makespan(),
        });
        Continue(())
    }

    /// Solves the machine's 1|rj,qj|Cmax on the graph's heads and tails within
    /// what is left of the limits, and returns its least makespan, leaving
    /// the sequence in the workspace. While no machine has an order, the
    /// solve's lower bound also raises the shop's. Breaks when the limits are
    /// reached before the solve or cut it short.
    fn solve_machine(&mut self, machine: MachineId) -> ControlFlow<StopReason, i64> {
        self.statistics.elapsed = self.start.elapsed();
        if let Some(stop) = self.limits.reached_by(&self.statistics) {
            return Break(stop);
        }
        let operations = &self.machine_operations[machine.index()];
        let (heads, tails) = (self.graph.heads(), self.graph.tails());
        self.heads.clear();
        self.heads
            .extend(operations.iter().map(|operation| heads[operation.index()]));
        self.processing_times.clear();
        self.processing_times.extend(
            operations
                .iter()
                .map(|&operation| self.instance.operation(operation).processing_time),
        );
        self.tails.clear();
        self.tails
            .extend(operations.iter().map(|operation| tails[operation.index()]));

        // Neither limit is reached, so at least one node and some time are
        // left, and Carlier's root node, which it always evaluates, fits.
        let remaining = Limits {
            time: self
                .limits
                .time
                .map(|time| time.saturating_sub(self.statistics.elapsed)),
            nodes: self.limits.nodes.map(|nodes| nodes - self.statistics.nodes),
        };
        self.carlier
            .solve(&self.heads, &self.processing_times, &self.tails, remaining)
            .expect("refuse_out_of_range keeps every machine within Carlier's range");
        self.statistics.nodes += self.carlier.statistics().nodes;
        if self.sequenced.is_empty() {
            // Without machine arcs, every schedule of the shop restricted to
            // this machine is a schedule of its one-machine problem.
            let bound = self.carlier.lower_bound().expect("the machine has operations");
            self.lower_bound = self.lower_bound.max(bound);
        }
        if !self.carlier.is_optimal() {
            let is_budget_spent = self.limits.nodes.is_some_and(|nodes| self.statistics.nodes >= nodes);
            return Break(if is_budget_spent {
                StopReason::NodeLimit
            } else {
                StopReason::TimeLimit
            });
        }
        Continue(self.carlier.makespan().expect("the machine has operations"))
    }

    /// Copies the workspace's sequence, as operations of `machine`, into
    /// `candidate`, since the next solve replaces it.
    fn save_sequence(&mut self, machine: MachineId) {
        let operations = &self.machine_operations[machine.index()];
        self.candidate.clear();
        self.candidate
            .extend(self.carlier.sequence().iter().map(|job| operations[job.index()]));
    }

    /// Evaluates the graph under `orders`. A cycle leaves the graph empty.
    fn evaluate(&mut self) -> Result<(), CycleError> {
        match self.graph.evaluate(self.instance, &self.orders) {
            Ok(()) => Ok(()),
            Err(EvaluationError::Cycle) => Err(CycleError),
            Err(error) => unreachable!("every order lists operations of its own machine once, yet: {error}"),
        }
    }

    /// Returns the makespan of the orders once every machine has one.
    fn complete_makespan(&mut self) -> Option<i64> {
        if !self.pending.is_empty() {
            return None;
        }
        // A limit may have stopped a reoptimisation while the graph lacked
        // one machine's order.
        self.evaluate().expect("every accepted order keeps the orders acyclic");
        Some(self.graph.makespan())
    }
}
