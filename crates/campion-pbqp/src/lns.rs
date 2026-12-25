//! Large neighbourhood search through assumptions: the unified
//! decomposition-guided variable neighbourhood search (UDGVNS) of Ouali,
//! Allouche, de Givry, Loudni, Lebbah, Loukil and Boizumault (2020), which
//! toulbar2 runs as `-vns`.
//!
//! [`solve`] starts from the solution of
//! [descent](local_search::Method::Descent) without restarts: RN and one
//! descent. It then repeatedly frees a neighbourhood of k nodes, fixes every
//! other node to the incumbent, and repairs the neighbourhood exactly, under
//! a discrepancy limit L.
//!
//! **Movable nodes.** Only movable nodes, those with at least two options of
//! finite unary cost, are freed or fixed. Every other node has at most one
//! option it can take, so it needs no assumption. k_max is the number of
//! movable nodes.
//!
//! **Clusters.** The clusters are the bags of the min-fill tree
//! decomposition of the interaction graph ([`tree_decomposition::min_fill`]),
//! each restricted to the movable nodes. An empty bag is dropped, and so is a
//! bag that a neighbouring bag in the tree contains; of two equal neighbouring
//! bags, the one of lower index stays.
//!
//! **Neighbourhoods.** A repair below k_max takes the next cluster of a cycle
//! that visits every cluster once in a seeded random order, with a new order
//! each time round. Its neighbourhood is k of the cluster's nodes, drawn
//! uniformly, or, if the cluster has fewer, the whole cluster and then the
//! movable nodes that a breadth-first search over the interaction graph from
//! the cluster's nodes, in a random order, reaches first. When that search
//! runs out of nodes, it goes on from the unreached movable node of lowest
//! id. At k_max the neighbourhood is every movable node.
//!
//! **Repairs.** A repair assumes the incumbent's option at every movable node
//! outside the neighbourhood and solves the rest by
//! [`crate::exact::Config::DFS_BAB_WDEG_EDAC`] without an RN seed, with the
//! incumbent as its warm start, so that it prunes against the incumbent's
//! cost, and with the discrepancy limit L
//! ([`crate::exact::Inputs::discrepancy_limit`]), within the nodes and time
//! left. RII is on when the decomposition restricted to the neighbourhood has
//! width at most 2, so that the reductions solve a forest or series-parallel
//! neighbourhood without branching. A repair improves when it ends with a
//! solution cheaper than the incumbent, which then replaces the incumbent. A
//! solution of equal cost with a lexicographically smaller assignment also
//! replaces it, but is not an improvement and is not reported to the
//! observer.
//!
//! **Growth.** These are toulbar2's defaults. k starts at k_min = 4 and L at
//! 1, each at most its largest value: k_max, and L_max, the summed domain
//! sizes less one of the movable nodes, which no search path exceeds. After a
//! repair that improves, both return to their start. After one that does not,
//! k grows by one (Add1) while it is below the size of the largest cluster
//! plus the number of clusters less one, and otherwise jumps to k_max (Jump).
//! After a failed repair at k_max, L doubles (Mult2), at most to L_max, and k
//! returns to k_min.
//!
//! **Without a start.** If descent finds no solution of finite cost, k stays
//! at k_max, and repairs run without assumptions or warm start, L doubling
//! after each, until one finds a solution.
//!
//! **Stopping.** The search stops when the nodes or the time run out, when
//! the observer stops it, and when a repair at k_max ends `Optimal` or
//! `Infeasible`. Such a repair covered every assignment of the movable nodes
//! without cutting a branch, so nothing is cheaper than the incumbent. Each
//! failed repair at k_max doubles L until L_max, where no branch is cut, so
//! an unlimited search always reaches that point.
//!
//! # Result
//!
//! LNS finds solutions and proves nothing. Its outcome is
//! [`Outcome::Feasible`] with the incumbent and no lower bound, or
//! [`Outcome::Unknown`] without one, never `Optimal` or `Infeasible`. That
//! holds when descent proves its start optimal, when RN proves the instance
//! infeasible, and when a repair at k_max exhausts the search. A repair's
//! bounds and claims hold only under its assumptions, so none is reported:
//! the observer hears of the start solution and each improving solution, and
//! of no bound. A proof ([`proof::solve_lns`](crate::proof::solve_lns))
//! therefore logs only these solutions and concludes the bounds they give,
//! since no proof is logged of the repairs. A user who needs a proved optimum
//! runs an exact configuration.
//!
//! The solutions come from local search and the exact solver, which price
//! them with the checker over the original tables.
//!
//! **Budget.** The statistics count the search nodes of the repairs, not
//! descent's moves. The elapsed time and the time limit include descent. Each
//! repair gets the nodes and time left, so the last one can use the rest of
//! the budget.
//!
//! **Determinism.** One `SplitMix64` that [`Config::seed`] seeds draws the
//! cluster order and the neighbourhoods, and descent draws from its
//! own generator with the same seed. The repairs are deterministic and count
//! their work in nodes, so the same instance, seed and node limit give the
//! same solutions, statistics and repairs on every run. A time limit stops
//! the search at a point that depends on the machine.
//!
//! **Setup.** [`Solved::setup`] sums, over the repairs, the time from the
//! start of each repair to the end of its root's propagation, or to its end
//! if the root never propagated: building the assumptions, the search graph
//! and the root. It bounds the time spent setting up assumptions from above,
//! since it includes the root propagation of the neighbourhood itself.
//!
//! ```
//! use campion_core::{Limits, Status};
//! use campion_pbqp::Instance;
//! use campion_pbqp::lns::{self, Config};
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
//! // Without limits the search ends once a repair of every node is exhausted,
//! // and still claims no optimum.
//! let solved = lns::solve(&instance, Config { seed: 7 }, Limits::default());
//! assert_eq!(solved.report.outcome.status(), Status::Feasible);
//! assert_eq!(solved.report.outcome.solution().unwrap().cost(), 12);
//! assert_eq!(lns::ID, "pbqp.lns");
//! # Ok::<(), campion_pbqp::BuildError>(())
//! ```

use std::time::{Duration, Instant};

use campion_core::{Limits, Outcome, Report, Solution, Statistics};
use campion_random::SplitMix64;

use crate::exact::{Decision, ExactCost, Observer, Shared, Unobserved};
use crate::local_search::{self, is_movable};
use crate::model::{Assignment, Instance, NodeId};
use crate::tree_decomposition::{self, TreeDecomposition};

mod neighbourhood;
pub(crate) mod repair;

use neighbourhood::{Clusters, neighbourhood};
use repair::{Repair, has_width_at_most_two, precedes};

/// The registry id of LNS.
pub const ID: &str = "pbqp.lns";

/// The settings of [`solve`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Config {
    /// Seeds descent and the draws of clusters and neighbourhoods.
    pub seed: u64,
}

/// The size of the first neighbourhood, k_min, toulbar2's default.
const K_MIN: usize = 4;

/// The first discrepancy limit, toulbar2's default.
const FIRST_DISCREPANCY_LIMIT: u64 = 1;

/// The result of [`solve`]: the core report, and how many repairs ran and
/// how long they took to set up.
#[derive(Debug, Clone, PartialEq)]
pub struct Solved<C> {
    pub report: Report<C, Assignment>,
    /// The exact repairs that ran.
    pub repairs: u64,
    /// The summed time from the start of each repair to the end of its
    /// root's propagation; see [Setup](self#result).
    pub setup: Duration,
}

/// Improves the descent solution of `instance` by large neighbourhood search
/// within `limits`; see the [module documentation](self) for the rules and
/// the claims.
pub fn solve<C: ExactCost>(instance: &Instance<C>, config: Config, limits: Limits) -> Solved<C> {
    solve_observed(instance, config, limits, &mut Unobserved)
}

/// [`solve`] that reports the start solution and each improving solution to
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
        incumbent: None,
        nodes: 0,
        repairs: 0,
        setup: Duration::ZERO,
        is_stopped: false,
        observer,
    };
    search.run(config.seed);
    search.into_solved()
}

/// [`solve_observed`] as a primal worker of a portfolio, which runs until
/// `shared` stops it, without limits of its own. Before each repair it
/// adopts the shared incumbent's solution, without reporting it, if that is
/// new and precedes its own incumbent, and then restarts from the first
/// neighbourhood size and discrepancy limit. Its repair nodes count towards
/// the shared node limit.
///
/// It asks the shared control whether to go on before each RN step and each
/// move of its start, before the min-fill decomposition and each of its
/// eliminations, before each repair and at each node of a repair. Once the
/// control stops, it starts nothing new; a start that a stop cut short still
/// becomes the incumbent and is reported, since local search reports only
/// complete assignments that the checker prices.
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
        incumbent: None,
        nodes: 0,
        repairs: 0,
        setup: Duration::ZERO,
        is_stopped: false,
        observer,
    };
    search.run(config.seed);
    search.into_solved()
}

/// The state of one LNS solve.
struct Search<'a, 'o, C: ExactCost, O: ?Sized> {
    instance: &'a Instance<C>,
    limits: Limits,
    /// The portfolio's incumbent and control, for a primal worker, which
    /// replace the limits.
    shared: Option<&'a Shared<'a, C>>,
    /// The epoch of the shared incumbent's solution at the last look.
    seen_epoch: u64,
    start: Instant,
    incumbent: Option<Solution<C, Assignment>>,
    /// The search nodes of the repairs so far.
    nodes: u64,
    repairs: u64,
    setup: Duration,
    /// Whether the observer asked to stop.
    is_stopped: bool,
    observer: &'o mut O,
}

/// How a repair ended.
#[derive(Debug, Clone, Copy)]
struct Repaired {
    /// It found a solution cheaper than the incumbent.
    improved: bool,
    /// It ended `Optimal` or `Infeasible`, so it cut no branch.
    exhausted: bool,
}

impl<C: ExactCost, O: Observer<C> + ?Sized> Search<'_, '_, C, O> {
    /// Takes descent's solution as the start, then repairs neighbourhoods
    /// until the search stops.
    fn run(&mut self, seed: u64) {
        let descent = local_search::Config {
            method: local_search::Method::Descent,
            seed,
        };
        let stop = self.shared.map(Shared::control);
        let start = local_search::solve_until(self.instance, descent, Limits::default(), stop);
        match start.outcome {
            // A proof of the start says nothing about what LNS claims.
            Outcome::Infeasible => return,
            Outcome::Optimal { solution, .. } => {
                self.adopt(solution);
                return;
            }
            Outcome::Feasible { solution, .. } => self.adopt(solution),
            Outcome::Unknown { .. } => {}
        }
        // The decomposition is the last setup stage, so it starts only if a
        // repair could follow.
        if !self.is_stopped && self.remaining_limits().is_some() {
            self.repair_neighbourhoods(SplitMix64::new(seed));
        }
    }

    /// Repairs neighbourhoods whose size and discrepancy limit grow as the
    /// [module documentation](self) describes, until a limit, the observer
    /// or an exhausted repair at k_max stops the search.
    fn repair_neighbourhoods(&mut self, mut random: SplitMix64) {
        let is_movable: Vec<bool> = (0..self.instance.node_count())
            .map(|node| is_movable(self.instance, NodeId::new(node)))
            .collect();
        let movable: Vec<NodeId> = (0..self.instance.node_count())
            .filter(|&node| is_movable[node])
            .map(NodeId::new)
            .collect();
        let stop = self.shared.map(Shared::control);
        let Some(decomposition) = tree_decomposition::min_fill_until(self.instance, stop) else {
            return;
        };
        let mut clusters = Clusters::new(&decomposition, &is_movable);
        let largest_size = movable.len();
        let largest_limit = movable
            .iter()
            .map(|&node| self.instance.domain_size(node) as u64 - 1)
            .fold(0, u64::saturating_add);
        let first_size = K_MIN.min(largest_size);
        let first_limit = FIRST_DISCREPANCY_LIMIT.min(largest_limit);

        let mut size = if self.incumbent.is_some() {
            first_size
        } else {
            largest_size
        };
        let mut discrepancy_limit = first_limit;
        while let Some(limits) = self.remaining_limits() {
            if self.adopt_shared_best() {
                size = first_size;
                discrepancy_limit = first_limit;
            }
            let freed = if size == largest_size {
                movable.clone()
            } else {
                let cluster = clusters.draw(&mut random);
                neighbourhood(self.instance, cluster, size, &is_movable, &mut random)
            };
            let repaired = self.repair(&decomposition, &is_movable, &freed, discrepancy_limit, limits);
            if self.is_stopped || (repaired.exhausted && size == largest_size) {
                return;
            }
            if repaired.improved {
                size = first_size;
                discrepancy_limit = first_limit;
            } else if size == largest_size {
                discrepancy_limit = discrepancy_limit.saturating_mul(2).min(largest_limit);
                if self.incumbent.is_some() {
                    size = first_size;
                }
            } else if size < clusters.jump_size() {
                size = (size + 1).min(largest_size);
            } else {
                size = largest_size;
            }
        }
    }

    /// Repairs the neighbourhood `freed` under `discrepancy_limit` and
    /// `limits`, with every other movable node fixed to the incumbent, and
    /// adopts a cheaper solution that the repair finds.
    fn repair(
        &mut self,
        decomposition: &TreeDecomposition,
        is_movable: &[bool],
        freed: &[NodeId],
        discrepancy_limit: u64,
        limits: Limits,
    ) -> Repaired {
        let mut is_freed = vec![false; self.instance.node_count()];
        for node in freed {
            is_freed[node.index()] = true;
        }
        let assumptions = self.incumbent.as_ref().map_or_else(Vec::new, |incumbent| {
            (0..self.instance.node_count())
                .filter(|&node| is_movable[node] && !is_freed[node])
                .map(|node| Decision::Assign {
                    node: NodeId::new(node),
                    option: incumbent.assignment()[node],
                })
                .collect()
        });
        let repaired = repair::repair(
            self.instance,
            Repair {
                assumptions,
                warm_start: self.incumbent.as_ref(),
                rii: has_width_at_most_two(decomposition, &is_freed),
                discrepancy_limit: Some(discrepancy_limit),
                limits,
                parent: self.shared.map(Shared::control),
            },
            self.incumbent.as_ref().map(Solution::cost),
            &mut *self.observer,
        );
        self.is_stopped |= repaired.is_stopped;
        self.setup += repaired.setup;
        self.nodes += repaired.nodes;
        if let Some(shared) = self.shared {
            shared.add_nodes(repaired.nodes);
        }
        self.repairs += 1;

        let found = repaired.solution;
        let improved = found.as_ref().is_some_and(|solution| {
            self.incumbent
                .as_ref()
                .is_none_or(|incumbent| solution.cost() < incumbent.cost())
        });
        // An equal-cost, lexicographically smaller solution replaces the
        // incumbent silently; it is not an improvement and was not reported.
        let replaces = found.as_ref().is_some_and(|solution| {
            self.incumbent
                .as_ref()
                .is_none_or(|incumbent| precedes(solution, incumbent))
        });
        if replaces {
            self.incumbent = found;
        }
        Repaired {
            improved,
            exhausted: repaired.exhausted,
        }
    }

    /// Makes the start `solution` the incumbent and reports it.
    fn adopt(&mut self, solution: Solution<C, Assignment>) {
        let flow = self.observer.on_solution(solution.cost(), solution.assignment());
        self.is_stopped = flow.is_break();
        self.incumbent = Some(solution);
    }

    /// Makes the shared incumbent's solution the incumbent, without
    /// reporting it, if it changed since the last look and precedes the
    /// incumbent, and returns whether it did.
    fn adopt_shared_best(&mut self) -> bool {
        let Some(best) = self.shared.and_then(|shared| shared.newer_best(&mut self.seen_epoch)) else {
            return false;
        };
        let Some(solution) = Solution::new(best.assignment.clone(), best.cost.clone()) else {
            return false;
        };
        let precedes_incumbent = self
            .incumbent
            .as_ref()
            .is_none_or(|incumbent| precedes(&solution, incumbent));
        if precedes_incumbent {
            self.incumbent = Some(solution);
        }
        precedes_incumbent
    }

    /// Returns the nodes and time left for the next repair, or `None` if a
    /// limit is reached or the shared control stops the search.
    fn remaining_limits(&self) -> Option<Limits> {
        if let Some(shared) = self.shared {
            return shared.remaining();
        }
        let elapsed = self.start.elapsed();
        let statistics = Statistics {
            nodes: self.nodes,
            elapsed,
        };
        if self.limits.is_reached_by(&statistics) {
            return None;
        }
        Some(Limits {
            time: self.limits.time.map(|time| time - elapsed),
            nodes: self.limits.nodes.map(|nodes| nodes - self.nodes),
        })
    }

    /// Returns the result: the incumbent, if any, without a bound.
    fn into_solved(self) -> Solved<C> {
        let outcome = match self.incumbent {
            Some(solution) => Outcome::Feasible { solution, bound: None },
            None => Outcome::Unknown { bound: None },
        };
        let statistics = Statistics {
            nodes: self.nodes,
            elapsed: self.start.elapsed(),
        };
        Solved {
            report: Report { outcome, statistics },
            repairs: self.repairs,
            setup: self.setup,
        }
    }
}

#[cfg(test)]
mod tests;
