//! Fusion moves (Lempitsky, Rother, Roth and Blake, 2010) done as large
//! neighbourhood search over a pool of solutions.
//!
//! [`solve`] keeps a pool of solutions and repeatedly fuses two of them: it
//! restricts every node to the two options the solutions give it, through
//! assumptions, and runs the exact repair of [LNS](crate::lns) on what is
//! left, under a node cap. No QPBO step is needed: the exact solver searches
//! the restricted instance directly.
//!
//! **Pool.** The pool holds at most 8 solutions of finite cost, all with
//! different assignments, in incumbent order: by cost, then by
//! lexicographic assignment. Its first solution is the incumbent.
//!
//! **Sources.** The pool starts with the solutions of, in this order,
//! `pbqp.rn_llvm`, descent and tabu search
//! ([`local_search::Method`]), each seeded with [`Config::seed`] and under a
//! budget of 10,000 moves, and beam RN ([`heuristic::beam`]) of width 4. A
//! wider beam costs too much on the largest compiler instances,
//! and beam RN, like RN, reads no limits. When the pool has no pair left to
//! fuse, a *refill* runs local search again, from a random start rather than
//! RN's assignment, since searches from RN's assignment tend to return the
//! solutions the pool holds already: the r-th refill, counting from 1, runs
//! descent when r is odd and tabu search when it is even, seeded with the
//! seed plus r, under a budget of 10,000 moves. Its start takes at every
//! node an option drawn uniformly among those of finite unary cost. Fusion
//! results are the remaining source, and the incumbent is always in the
//! pool.
//!
//! **Replacement.** A solution whose assignment is already in the pool is
//! dropped. A source's solution always enters, and replaces the last
//! solution of a full pool, so that refills bring new material. A fusion's
//! result enters when the pool has room or when it precedes the last
//! solution, which it then replaces.
//!
//! **Pairs.** Each pair of pool solutions is fused at most once. The next
//! pair is drawn uniformly from the pairs not yet fused, by one `SplitMix64`
//! that the seed seeds. A fusion that exhausts its restricted instance has
//! searched every solution that its result could form with either input, so
//! its result counts as already fused with both.
//!
//! **Fusions.** Only movable nodes, those with at least two options of
//! finite unary cost, take assumptions; at every other node both solutions
//! take the one option of finite cost. A fusion of solutions a and b assumes
//! aᵢ at every movable node i where aᵢ = bᵢ, and removes every option other
//! than aᵢ and bᵢ where they differ. It runs the repair of
//! [`lns`](crate::lns) by
//! [`exact::Config::DFS_BAB_WDEG_EDAC`](crate::exact::Config::DFS_BAB_WDEG_EDAC), with the
//! better of a and b as its warm start and no discrepancy limit, under a cap
//! of 1,000 search nodes and within the nodes and time left. RII is on when
//! the min-fill tree decomposition restricted to the nodes where a and b
//! differ has width at most 2, as in LNS. The fusion's result is the
//! repair's solution when it precedes the warm start, and the warm start
//! otherwise, so a fusion never returns a solution worse than the better of
//! its two inputs.
//!
//! **Stopping.** The search stops when the nodes or the time run out, when
//! the observer stops it, when a source proves its solution optimal or RN
//! proves the instance infeasible, and before the refill that would follow
//! 32 refills in a row that left the incumbent unimproved. A refill leaves
//! the incumbent unimproved when its cost is the same at the next refill.
//!
//! # Result
//!
//! Fusion finds solutions and proves nothing, as LNS does: its outcome is
//! [`Outcome::Feasible`] with the incumbent and no lower bound, or
//! [`Outcome::Unknown`] without one, never `Optimal` or `Infeasible`, also
//! when a source proves its solution optimal or the instance infeasible. The
//! observer hears of each solution that is cheaper than the incumbent, and of
//! no bound, so a proof ([`proof::solve_fusion`](crate::proof::solve_fusion))
//! logs only these solutions and concludes the bounds they give. A fusion's
//! bounds hold only under its assumptions, so no proof is logged of it.
//!
//! **Budget.** The statistics count the search nodes of the fusions and the
//! moves of local search; RN and beam RN steps are not counted. The elapsed
//! time and the time limit include everything. The node cap of a fusion and
//! the move budget of local search shrink to the nodes left.
//!
//! **Determinism.** The pair draws come from the generator that the seed
//! seeds, and local search from its own generators seeded as above.
//! Every part counts its work in nodes or moves, so the same instance, seed
//! and node limit give the same solutions, statistics and fusions on every
//! run. A time limit stops the search at a point that depends on the machine.
//!
//! ```
//! use campion_core::{Limits, Status};
//! use campion_pbqp::Instance;
//! use campion_pbqp::fusion::{self, Config};
//!
//! // Four nodes that pay 5 for each pair that agrees, with two options each.
//! let mut builder = Instance::<i64>::builder();
//! let nodes: Vec<_> = (0..4).map(|_| builder.add_node(vec![0, 1])).collect::<Result<_, _>>()?;
//! let differ = builder.add_matrix(2, 2, vec![5, 0, 0, 5])?;
//! for (first, second) in [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)] {
//!     builder.add_edge(nodes[first], nodes[second], differ)?;
//! }
//! let instance = builder.build()?;
//!
//! let limits = Limits { nodes: Some(10_000), ..Limits::default() };
//! let solved = fusion::solve(&instance, Config { seed: 7 }, limits);
//! assert_eq!(solved.report.outcome.status(), Status::Feasible);
//! assert_eq!(solved.report.outcome.solution().unwrap().cost(), 12);
//! assert_eq!(fusion::ID, "pbqp.fusion");
//! # Ok::<(), campion_pbqp::BuildError>(())
//! ```

use std::num::NonZeroUsize;
use std::ops::ControlFlow;
use std::time::Instant;

use campion_core::{Cost, Limits, Outcome, Report, Solution, Statistics, StopReason};
use campion_random::SplitMix64;

use crate::exact::{Decision, ExactCost, Observer, Shared, Unobserved};
use crate::heuristic::{self, beam};
use crate::lns::repair::{self, Repair, has_width_at_most_two, precedes};
use crate::local_search::{self, is_movable};
use crate::model::{Assignment, Instance, NodeId};
use crate::search::Control;
use crate::tree_decomposition::{self, TreeDecomposition};

mod pool;

use pool::{Entry, Pool};

/// The registry id of fusion.
pub const ID: &str = "pbqp.fusion";

/// The settings of [`solve`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Config {
    /// Seeds local search and the draws of pairs.
    pub seed: u64,
}

/// The most search nodes one fusion may use.
const FUSION_NODES: u64 = 1_000;

/// The move budget of each local search.
const MOVES: u64 = 10_000;

/// The width of the beam RN source.
const BEAM_WIDTH: NonZeroUsize = NonZeroUsize::new(4).expect("4 is not zero");

/// The refills in a row that leave the incumbent unimproved before the
/// search stops.
const STALLED_REFILLS: u32 = 32;

/// The result of [`solve`]: the core report, how many fusions and refills
/// ran, and why the search stopped.
#[derive(Debug, Clone, PartialEq)]
pub struct Solved<C> {
    pub report: Report<C, Assignment>,
    pub fusions: u64,
    pub refills: u64,
    /// [`StopReason::Completed`] when a source settled the instance or the
    /// refills stalled, [`StopReason::External`] when the observer stopped
    /// the search, and otherwise the limit that stopped it, the node limit
    /// when both are reached.
    pub stop: StopReason,
}

/// Improves on the solutions of RN, local search and beam RN by fusing pairs
/// of them within `limits`; see the [module documentation](self) for the
/// rules and the claims.
pub fn solve<C: ExactCost>(instance: &Instance<C>, config: Config, limits: Limits) -> Solved<C> {
    solve_observed(instance, config, limits, &mut Unobserved)
}

/// [`solve`] that reports each solution cheaper than the incumbent to
/// `observer`, which can also stop the search. It reports no bound.
pub fn solve_observed<C: ExactCost, O: Observer<C> + ?Sized>(
    instance: &Instance<C>,
    config: Config,
    limits: Limits,
    observer: &mut O,
) -> Solved<C> {
    let mut search = Search {
        instance,
        limits,
        shared: None,
        seen_epoch: 0,
        start: Instant::now(),
        pool: Pool::default(),
        nodes: 0,
        fusions: 0,
        refills: 0,
        is_stopped: false,
        observer,
    };
    let stop = search.run(config.seed);
    search.into_solved(stop)
}

/// [`solve_observed`] as a primal worker of a portfolio, which runs until
/// `shared` stops it, without limits of its own. Before each fusion or
/// refill it adds the shared incumbent's solution to the pool as a source,
/// without reporting it, if that is new and precedes the pool's best. Its
/// fusion nodes count towards the shared node limit; the moves of its local
/// searches do not.
///
/// It asks the shared control whether to go on before each source, before
/// the min-fill decomposition, before each fusion and refill, and inside
/// them: RN before each of its steps, beam RN before each entry's
/// reductions, the decomposition before each elimination, local search
/// before each move and fusions at each node. Once the control stops, it
/// starts nothing new; a local search that a stop cut short still offers the
/// complete, checked solution it had found.
pub(crate) fn solve_shared<C: ExactCost, O: Observer<C> + ?Sized>(
    instance: &Instance<C>,
    config: Config,
    shared: &Shared<'_, C>,
    observer: &mut O,
) -> Solved<C> {
    let mut search = Search {
        instance,
        limits: Limits::default(),
        shared: Some(shared),
        seen_epoch: 0,
        start: Instant::now(),
        pool: Pool::default(),
        nodes: 0,
        fusions: 0,
        refills: 0,
        is_stopped: false,
        observer,
    };
    let stop = search.run(config.seed);
    search.into_solved(stop)
}

/// The state of one fusion solve.
struct Search<'a, 'o, C: ExactCost, O: ?Sized> {
    instance: &'a Instance<C>,
    limits: Limits,
    /// The portfolio's incumbent and control, for a primal worker, which
    /// replace the limits.
    shared: Option<&'a Shared<'a, C>>,
    /// The epoch of the shared incumbent's solution at the last look.
    seen_epoch: u64,
    start: Instant,
    pool: Pool<C>,
    /// The search nodes of the fusions and the moves of local search so far.
    nodes: u64,
    fusions: u64,
    refills: u64,
    /// Whether the observer asked to stop.
    is_stopped: bool,
    observer: &'o mut O,
}

/// The facts about the instance that every fusion reads.
struct Structure {
    is_movable: Vec<bool>,
    decomposition: TreeDecomposition,
}

impl Structure {
    /// Returns the structure of `instance`, or `None` if `stop`, which the
    /// decomposition asks before each elimination, says to stop.
    fn new<C: ExactCost>(instance: &Instance<C>, stop: Option<&Control>) -> Option<Self> {
        Some(Self {
            is_movable: (0..instance.node_count())
                .map(|node| is_movable(instance, NodeId::new(node)))
                .collect(),
            decomposition: tree_decomposition::min_fill_until(instance, stop)?,
        })
    }
}

impl<'a, C: ExactCost, O: Observer<C> + ?Sized> Search<'a, '_, C, O> {
    /// Fills the pool from the start sources, then fuses pairs and refills
    /// the pool until the search stops, and returns why it stopped.
    fn run(&mut self, seed: u64) -> StopReason {
        if self.fill_start(seed).is_break() {
            return StopReason::Completed;
        }
        if let Err(reason) = self.remaining() {
            return reason;
        }
        let Some(structure) = Structure::new(self.instance, self.control()) else {
            return self
                .remaining()
                .expect_err("the decomposition stops only once the control must stop");
        };
        let mut random = SplitMix64::new(seed);
        let mut stalled = 0;
        let mut cost_at_refill = None;
        loop {
            let limits = match self.remaining() {
                Ok(limits) => limits,
                Err(reason) => return reason,
            };
            self.adopt_shared_best();
            if let Some(pair) = self.pool.draw_pair(&mut random) {
                self.fuse(&structure, pair, limits);
                continue;
            }
            let cost = self.pool.best().map(Solution::cost);
            if self.refills > 0 {
                let improved = cost
                    .clone()
                    .is_some_and(|cost| cost_at_refill.is_none_or(|before| cost < before));
                stalled = if improved { 0 } else { stalled + 1 };
            }
            if stalled == STALLED_REFILLS {
                return StopReason::Completed;
            }
            cost_at_refill = cost;
            self.refills += 1;
            let method = if self.refills % 2 == 1 {
                local_search::Method::Descent
            } else {
                local_search::Method::Tabu
            };
            let config = local_search::Config {
                method,
                seed: seed.wrapping_add(self.refills),
            };
            let report = local_search::solve_from_random(self.instance, config, capped(limits, MOVES), self.control());
            if self.offer_local_search(report).is_break() {
                return StopReason::Completed;
            }
        }
    }

    /// Offers the start sources' solutions to the pool, in the order of the
    /// [module documentation](self), while the search may go on. Breaks if a
    /// source settles the instance.
    fn fill_start(&mut self, seed: u64) -> ControlFlow<()> {
        if let Some(rn) = heuristic::run_until(self.instance, heuristic::Config::RN_LLVM, self.control()) {
            self.offer_source(rn.outcome(self.instance))?;
        }
        for method in [local_search::Method::Descent, local_search::Method::Tabu] {
            let Ok(limits) = self.remaining() else {
                return ControlFlow::Continue(());
            };
            let config = local_search::Config { method, seed };
            let report = local_search::solve_until(self.instance, config, capped(limits, MOVES), self.control());
            self.offer_local_search(report)?;
        }
        if self.remaining().is_ok()
            && let Some(beamed) = beam::run_until(self.instance, BEAM_WIDTH, self.control())
        {
            self.offer_source(beamed.outcome(self.instance))?;
        }
        ControlFlow::Continue(())
    }

    /// Counts the moves of a local search's `report` and offers its solution
    /// to the pool. Breaks if the search settled the instance.
    fn offer_local_search(&mut self, report: Report<C, Assignment>) -> ControlFlow<()> {
        self.nodes += report.statistics.nodes;
        self.offer_source(report.outcome)
    }

    /// Offers a source's solution to the pool. Breaks if the source proved
    /// the solution optimal or the instance infeasible; the solution of an
    /// optimal outcome still enters.
    fn offer_source(&mut self, outcome: Outcome<C, Assignment>) -> ControlFlow<()> {
        match outcome {
            Outcome::Infeasible => ControlFlow::Break(()),
            Outcome::Optimal { solution, .. } => {
                self.offer(solution, Entry::Source);
                ControlFlow::Break(())
            }
            Outcome::Feasible { solution, .. } => {
                self.offer(solution, Entry::Source);
                ControlFlow::Continue(())
            }
            Outcome::Unknown { .. } => ControlFlow::Continue(()),
        }
    }

    /// Offers `solution` to the pool under `entry`, and reports it if it is
    /// cheaper than the incumbent.
    fn offer(&mut self, solution: Solution<C, Assignment>, entry: Entry) {
        let is_cheaper = self.pool.best().is_none_or(|best| solution.cost() < best.cost());
        if is_cheaper {
            let flow = self.observer.on_solution(solution.cost(), solution.assignment());
            self.is_stopped |= flow.is_break();
        }
        self.pool.offer(solution, entry);
    }

    /// Adds the shared incumbent's solution to the pool as a source, without
    /// reporting it, if it changed since the last look and precedes the
    /// pool's best.
    fn adopt_shared_best(&mut self) {
        let Some(best) = self.shared.and_then(|shared| shared.newer_best(&mut self.seen_epoch)) else {
            return;
        };
        let Some(solution) = Solution::new(best.assignment.clone(), best.cost.clone()) else {
            return;
        };
        if self.pool.best().is_none_or(|pool_best| precedes(&solution, pool_best)) {
            self.pool.offer(solution, Entry::Source);
        }
    }

    /// Fuses `pair` within `limits` and offers the result to the pool.
    fn fuse(&mut self, structure: &Structure, pair: [pool::Member<C>; 2], limits: Limits) {
        let [first, second] = &pair;
        let fused = fuse(
            self.instance,
            structure,
            [&first.solution, &second.solution],
            limits,
            self.control(),
            self.pool.best().map(Solution::cost),
            &mut *self.observer,
        );
        self.is_stopped |= fused.is_stopped;
        self.nodes += fused.nodes;
        if let Some(shared) = self.shared {
            shared.add_nodes(fused.nodes);
        }
        self.fusions += 1;
        // The repair reported the result already if it is cheaper than the
        // incumbent.
        let entry = Entry::Fusion {
            inputs: pair.map(|member| member.serial),
            exhausted: fused.exhausted,
        };
        self.pool.offer(fused.solution, entry);
    }

    /// Returns the shared control of a primal worker, which every stage
    /// asks whether to go on.
    fn control(&self) -> Option<&'a Control<'a>> {
        self.shared.map(Shared::control)
    }

    /// Returns the nodes and time left, or why the search must stop: the
    /// observer asked to stop, a limit is reached, or the shared control
    /// stops the search, for the reason it recorded or because another
    /// worker finished.
    fn remaining(&self) -> Result<Limits, StopReason> {
        if self.is_stopped {
            return Err(StopReason::External);
        }
        if let Some(shared) = self.shared {
            let control = shared.control();
            return shared
                .remaining()
                .ok_or_else(|| control.reason().unwrap_or(StopReason::Completed));
        }
        let elapsed = self.start.elapsed();
        let statistics = Statistics {
            nodes: self.nodes,
            elapsed,
        };
        if let Some(limit) = self.limits.reached_by(&statistics) {
            return Err(limit);
        }
        Ok(Limits {
            time: self.limits.time.map(|time| time - elapsed),
            nodes: self.limits.nodes.map(|nodes| nodes - self.nodes),
        })
    }

    /// Returns the result of a search that `stop` ended: the incumbent, if
    /// any, without a bound.
    fn into_solved(self, stop: StopReason) -> Solved<C> {
        let outcome = match self.pool.into_best() {
            Some(solution) => Outcome::Feasible { solution, bound: None },
            None => Outcome::Unknown { bound: None },
        };
        let statistics = Statistics {
            nodes: self.nodes,
            elapsed: self.start.elapsed(),
        };
        Solved {
            report: Report { outcome, statistics },
            fusions: self.fusions,
            refills: self.refills,
            stop,
        }
    }
}

/// The result of one fusion.
struct Fused<C> {
    /// The repair's solution if it precedes the better input, which
    /// otherwise it is.
    solution: Solution<C, Assignment>,
    /// The repair ended `Optimal` or `Infeasible`, so it searched every
    /// assignment that takes one of the two inputs' options at each node.
    exhausted: bool,
    nodes: u64,
    /// Whether the observer asked to stop.
    is_stopped: bool,
}

/// Fuses the two solutions `inputs` within `limits` and at most
/// [`FUSION_NODES`] nodes, until `parent`, if any, stops, and reports to
/// `observer` each solution found that is cheaper than `reported`, as the
/// [module documentation](self) describes.
fn fuse<C: ExactCost, O: Observer<C> + ?Sized>(
    instance: &Instance<C>,
    structure: &Structure,
    inputs: [&Solution<C, Assignment>; 2],
    limits: Limits,
    parent: Option<&Control>,
    reported: Option<C>,
    observer: &mut O,
) -> Fused<C> {
    let [first, second] = inputs;
    let better = if precedes(first, second) { first } else { second };
    let (assumptions, is_freed) = restriction(instance, &structure.is_movable, [first, second]);
    let repaired = repair::repair(
        instance,
        Repair {
            assumptions,
            warm_start: Some(better),
            rii: has_width_at_most_two(&structure.decomposition, &is_freed),
            discrepancy_limit: None,
            limits: capped(limits, FUSION_NODES),
            parent,
        },
        reported,
        observer,
    );
    let solution = match repaired.solution {
        Some(solution) if precedes(&solution, better) => solution,
        _ => better.clone(),
    };
    Fused {
        solution,
        exhausted: repaired.exhausted,
        nodes: repaired.nodes,
        is_stopped: repaired.is_stopped,
    }
}

/// Returns `limits` with at most `nodes` nodes.
fn capped(limits: Limits, nodes: u64) -> Limits {
    Limits {
        nodes: Some(limits.nodes.map_or(nodes, |left| left.min(nodes))),
        ..limits
    }
}

/// Returns the assumptions that restrict every movable node to the options
/// of the two `inputs`, and which nodes those leave free: the movable nodes
/// where the inputs differ.
fn restriction<C: Cost>(
    instance: &Instance<C>,
    is_movable: &[bool],
    inputs: [&Solution<C, Assignment>; 2],
) -> (Vec<Decision>, Vec<bool>) {
    let [first, second] = inputs.map(Solution::assignment);
    let mut assumptions = Vec::new();
    let mut is_freed = vec![false; instance.node_count()];
    for node in (0..instance.node_count()).filter(|&node| is_movable[node]) {
        let id = NodeId::new(node);
        if first[node] == second[node] {
            assumptions.push(Decision::Assign {
                node: id,
                option: first[node],
            });
            continue;
        }
        is_freed[node] = true;
        let removed = (0..instance.domain_size(id)).filter(|&option| option != first[node] && option != second[node]);
        assumptions.extend(removed.map(|option| Decision::Remove { node: id, option }));
    }
    (assumptions, is_freed)
}

#[cfg(test)]
mod tests;
