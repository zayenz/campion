//! Forward labelling, after Feillet, Dejax, Gendreau and Gueguen, "An exact algorithm
//! for the elementary shortest path problem with resource constraints: application to
//! some vehicle routing problems", Networks 44(3), 2004.
//!
//! [`solve`] finds a cheapest elementary path from the source to the sink within every
//! budget, or proves that none exists.
//!
//! # Labels
//!
//! A label is a path from the source: the node it ends at, its cost, its consumption of
//! each resource, the set of nodes it visits, and the label and edge it extends. The
//! search starts from the empty path at the source and extends labels oldest first,
//! along every edge to a node the label has not visited. A label that reaches the sink
//! is a complete path and is never extended.
//!
//! # Dominance
//!
//! At the same node, label A dominates label B when A costs at most as much as B, uses
//! at most as much of each resource, and visits a subset of B's nodes. Every completion
//! of B then also completes A, within the same budgets and at no higher cost. Cost and
//! resources alone are not enough: a label that visits a node that B does not cannot
//! take a completion through that node.
//!
//! Each node keeps a list of the labels that no other label there dominates. A new label
//! that a listed label dominates is dropped; of two equal labels the older stays. A new
//! label removes the listed labels it dominates, which are then never extended. Labels
//! live in an arena that only grows during a solve, so the ancestors of every label stay
//! there to rebuild its path.
//!
//! # Pruning
//!
//! The search drops a label when any of these holds:
//!
//! - Its consumption plus the [instance's](Instance) minimum consumption to the sink
//!   exceeds a budget in some resource.
//! - No walk of at most n - k edges leads from its node to the sink, where n is the
//!   number of nodes and k the number the label visits. A completion enters only nodes
//!   the label has not visited, so it has at most n - k edges.
//! - Its cost plus a lower bound on the cost of any completion is not below the cost of
//!   the best path found. A label's cost alone is never compared with the best path's,
//!   since a negative completion can lower it.
//!
//! The lower bound on a completion is the larger of two bounds, both valid for signed
//! costs, negative cycles and parallel edges:
//!
//! - The sum of all negative costs. A completion takes edges that are not on the label's
//!   path, each at most once, so it costs at least the sum of the negative costs among
//!   them.
//! - The least cost of a walk of at most n - k edges from the label's node to the sink.
//!   A completion is such a walk. At the start of each solve the workspace computes these
//!   costs for every node and edge count by Bellman-Ford rounds that each allow one more
//!   edge, which stay finite with negative cycles.
//!
//! # Limits and outcome
//!
//! Each label extended is a search node. Before it extends a label, the solve stops if
//! it has reached a [`Limits`] limit. The search is deterministic, so a node limit stops
//! it after the same extensions on every run.
//!
//! A solve that runs out of labels returns [`Optimal`](campion_core::Outcome::Optimal)
//! with a cheapest path, or [`Infeasible`](campion_core::Outcome::Infeasible). A solve
//! that a limit stopped returns [`Feasible`](campion_core::Outcome::Feasible) with the
//! cheapest path it found, or [`Unknown`](campion_core::Outcome::Unknown) if it found
//! none. Neither carries a bound, since the cost of a waiting label bounds nothing when
//! costs can be negative.
//!
//! [`LabellingWorkspace::counts`] reports the labels stored and the dominance checks of
//! the last solve. Forward labelling joins nothing and does not screen, so its join and
//! bucket counts are zero.

use campion_core::{Limits, Report};

use crate::search::{self, Effort, LabelSearch, Screening, Side};
use crate::{Instance, LabelCounts, PathReport};

/// Finds a cheapest elementary path within every budget by forward labelling, as the
/// [module documentation](self) describes.
///
/// ```
/// use campion_core::{Limits, SolutionChecker};
/// use campion_graph::{Digraph, NodeId};
/// use campion_resource_constrained_path::{Instance, labelling};
///
/// // Two ways from node 0 to node 2: one edge, or two edges through node 1.
/// let graph = Digraph::from_edges(3, &[0, 0, 1], &[2, 1, 2])?;
/// let consumption = vec![1, 1, 1];
/// let instance = Instance::new(graph, NodeId::new(0), NodeId::new(2), consumption, vec![2], vec![5, 1, 1])?;
///
/// let report = labelling::solve(&instance, Limits::default());
/// let solution = report.outcome.solution().unwrap();
/// assert_eq!(solution.cost(), 2);
/// assert_eq!(instance.check(solution), Ok(()));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn solve(instance: &Instance, limits: Limits) -> PathReport {
    LabellingWorkspace::default().solve(instance, limits)
}

/// The storage of [`solve`], kept between solves.
///
/// A pricing loop that solves many instances, or one instance repriced many times, can
/// reuse one workspace, so that its buffers grow to the largest search and stay. Each
/// solve clears it first, so earlier solves never change a result.
#[derive(Debug, Clone, Default)]
pub struct LabellingWorkspace {
    search: LabelSearch,
}

impl LabellingWorkspace {
    /// Solves as [`solve`] does, reusing this workspace's buffers.
    pub fn solve(&mut self, instance: &Instance, limits: Limits) -> PathReport {
        let mut effort = Effort::new(limits);
        // A label not at the sink misses at least the sink, so it has fewer than n - 1
        // edges and this cap never stops it.
        let max_edges = instance.graph().node_count() as usize - 1;
        self.search.start(instance, Side::Forward, max_edges, Screening::Off);
        let end = self.search.run(instance, None, &mut effort);
        let solution = self.search.best().map(|best| {
            let mut path: Vec<_> = self.search.edges_to_root(best).collect();
            path.reverse();
            search::solution(path, self.search.cost(best))
        });
        Report {
            outcome: search::outcome(solution, end),
            statistics: effort.into_statistics(),
        }
    }

    /// Returns the counts of the last solve, or zeros before the first.
    pub fn counts(&self) -> LabelCounts {
        self.search.counts()
    }
}
