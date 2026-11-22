//! The exhaustive solver of the crate, which is its oracle.
//!
//! It tries every set of nodes, so the solvers and the checker can be compared with it on
//! small graphs:
//!
//! ```
//! use campion_clique::brute_force::solve;
//! use campion_clique::{Instance, Problem};
//! use campion_core::{Limits, Outcome};
//! use campion_graph::{Graph, NodeId};
//!
//! // A triangle 0, 1, 2 with a pendant node 3 on node 2.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 2], &[1, 2, 0, 3])?;
//! let report = solve(&Instance::new(&graph, Problem::MaxClique), Limits::default())?;
//!
//! let Outcome::Optimal { solution: clique, .. } = report.outcome else { unreachable!() };
//! assert_eq!(clique.assignment(), &[NodeId::new(0), NodeId::new(1), NodeId::new(2)]);
//! assert_eq!(clique.cost(), 3);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, Statistics};
use campion_graph::{Graph, NodeId};

use crate::model::{Instance, Problem};

/// The most nodes that [`solve`] accepts, so that it examines at most 2³² sets.
pub const MAX_NODES: u32 = 32;

/// Solves the instance by examining every set of nodes, in ascending order of the bit
/// mask whose bit i stands for node i, and keeping the first best solution.
///
/// The solution's nodes are in ascending order and its cost is their number. Every graph
/// has a solution, so a finished solve is optimal.
///
/// Each set examined is a search node in the statistics. Before each set, it stops if
/// `limits` are reached, and then reports the best solution so far as feasible, or an
/// unknown outcome if it has none. Neither has a bound. The empty set comes first and is a
/// clique and an independent set, so once it is examined, only a minimum vertex cover can
/// end unknown.
///
/// A graph of more than [`MAX_NODES`] nodes is [`BruteForceError::TooManyNodes`].
pub fn solve(instance: &Instance<'_>, limits: Limits) -> Result<Report<i64, Vec<NodeId>>, BruteForceError> {
    let start = Instant::now();
    let graph = instance.graph();
    let node_count = graph.node_count();
    if node_count > MAX_NODES {
        return Err(BruteForceError::TooManyNodes { nodes: node_count });
    }
    let neighbours = neighbour_masks(graph);
    let problem = instance.problem();
    let mut statistics = Statistics::default();
    let mut best: Option<u64> = None;
    for set in 0..1_u64 << node_count {
        statistics.elapsed = start.elapsed();
        if limits.is_reached_by(&statistics) {
            return Ok(Report {
                outcome: stopped_outcome(best),
                statistics,
            });
        }
        statistics.nodes += 1;
        if is_solution(problem, set, &neighbours) && best.is_none_or(|best| is_better(problem, set, best)) {
            best = Some(set);
        }
    }
    statistics.elapsed = start.elapsed();
    let best = best.expect("every graph has a solution of each problem");
    Ok(Report {
        outcome: Outcome::Optimal {
            solution: solution(best),
            witness: (),
        },
        statistics,
    })
}

/// Returns the outcome of a solve that a limit stopped with `best` as its best set so far.
fn stopped_outcome(best: Option<u64>) -> Outcome<i64, Vec<NodeId>> {
    match best {
        Some(set) => Outcome::Feasible {
            solution: solution(set),
            bound: None,
        },
        None => Outcome::Unknown { bound: None },
    }
}

/// Returns, per node, the mask of its neighbours other than itself.
fn neighbour_masks(graph: &Graph) -> Vec<u64> {
    let mut masks = vec![0_u64; graph.node_count() as usize];
    for &[first, second] in graph.edges() {
        if first != second {
            masks[first.index()] |= 1 << second.index();
            masks[second.index()] |= 1 << first.index();
        }
    }
    masks
}

fn is_solution(problem: Problem, set: u64, neighbours: &[u64]) -> bool {
    let is_member = |node: usize| set & (1 << node) != 0;
    let mut nodes = 0..neighbours.len();
    match problem {
        Problem::MaxClique => nodes.all(|node| !is_member(node) || set & !(1 << node) & !neighbours[node] == 0),
        Problem::MaxIndependentSet => nodes.all(|node| !is_member(node) || set & neighbours[node] == 0),
        // Every edge of a node outside the cover needs its other end inside.
        Problem::MinVertexCover => nodes.all(|node| is_member(node) || neighbours[node] & !set == 0),
    }
}

fn is_better(problem: Problem, set: u64, best: u64) -> bool {
    problem
        .direction()
        .is_better(i64::from(set.count_ones()), i64::from(best.count_ones()))
}

fn solution(set: u64) -> Solution<i64, Vec<NodeId>> {
    let nodes = (0..u64::BITS)
        .filter(|&node| set & (1 << node) != 0)
        .map(NodeId::new)
        .collect();
    Solution::new(nodes, i64::from(set.count_ones())).expect("a set size is finite")
}

/// The reason the oracle gave no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BruteForceError {
    /// The graph has `nodes` nodes, more than [`MAX_NODES`].
    TooManyNodes { nodes: u32 },
}

impl Display for BruteForceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyNodes { nodes } => {
                write!(
                    formatter,
                    "{nodes} nodes are more than the {MAX_NODES} that brute force takes"
                )
            }
        }
    }
}

impl Error for BruteForceError {}
