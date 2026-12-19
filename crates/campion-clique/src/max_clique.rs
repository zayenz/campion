//! An exact maximum clique solver: branch and bound with greedy colouring bounds over
//! bitsets, in the style of MCS and BBMC.
//!
//! ```
//! use campion_clique::max_clique::solve;
//! use campion_clique::{Instance, Problem};
//! use campion_core::{Limits, Outcome, SolutionChecker};
//! use campion_graph::{Graph, NodeId};
//!
//! // A triangle 0, 1, 2 with a pendant node 3 on node 2.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 2], &[1, 2, 0, 3])?;
//! let report = solve(&graph, Limits::default());
//!
//! let Outcome::Optimal { solution: clique, .. } = report.outcome else { unreachable!() };
//! assert_eq!(clique.assignment(), &[NodeId::new(0), NodeId::new(1), NodeId::new(2)]);
//! assert_eq!(Instance::new(&graph, Problem::MaxClique).check(&clique), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The algorithm
//!
//! **Initial incumbent and bound.** The search starts from the greedy clique of
//! [`colouring::greedy_clique`] as its incumbent, the best clique so far. Every clique
//! needs a colour per node, so the colours that [`colouring::dsatur`] uses bound the
//! largest clique from above. When the two meet, the incumbent is optimal and no search is
//! needed, which settles graphs with no nodes, edgeless graphs and complete graphs.
//!
//! **Initial order.** A clique of more than k nodes lies in the k-core, so the search
//! drops each node whose core number is below the incumbent's size. It numbers the rest
//! in the reverse of a smallest-last order, the last node removed first, as MCS and BBMC
//! do, and works on a [`BitGraph`] of them in that order. The smallest-last order removes
//! the nodes one at a time, each time a node with the fewest neighbours among those left
//! and the lowest id among equals, as Prosser's minimum-width order does.
//!
//! **Colouring bound.** At each search node, the candidates are the nodes joined to every
//! node of the current clique. They are coloured greedily as BBMC does: colour 1 takes the
//! lowest-numbered candidate, then the lowest not joined to it, and so on, and the next
//! colour starts over on the candidates left. Nodes of one colour are pairwise apart, so a
//! candidate of colour c and the candidates before it hold no clique of more than c
//! nodes. This version leaves out MCS's recolouring (Re-NUMBER).
//!
//! **Branching.** Candidates are taken from the highest colour down. Each one first joins
//! the clique, and the search goes on with its neighbours among the candidates. Once that
//! subtree closes, the node leaves the candidates, so later branches exclude it.
//!
//! **Pruning.** A branch stops at the first candidate whose colour, added to the clique's
//! size, cannot exceed the incumbent's size. Colours never rise towards the front of the
//! list, so neither can any candidate left. Before the search, the core numbers prune
//! whole nodes, as above.
//!
//! # Limits
//!
//! Each search node is one step: before it, the solver stops if `limits` are reached, and
//! then counts it in the statistics. The solver is deterministic, so a node limit of N
//! stops it after exactly N search nodes, at the same point on every run. A stopped solve
//! is [`Outcome::Feasible`] with the best clique so far. The greedy clique is always there,
//! so the outcome is never [`Outcome::Unknown`]. A solve that the initial bound settles is
//! optimal under any limit, since it visits no search node.
//!
//! # The bound and its witness
//!
//! A stopped solve's bound is the number of colours of the DSATUR colouring, an upper
//! bound on the size of every clique, and its witness is that colouring. The witness of an
//! optimal solve that the colouring settles is the colouring too, and an optimal solve
//! that the search finishes has none. [`colouring::Instance::check_colouring`] confirms a
//! witness from the graph alone, and then the bound is its colour count:
//!
//! ```
//! use campion_clique::max_clique::solve;
//! use campion_core::{Limits, Outcome};
//! use campion_graph::Graph;
//! use campion_graph::colouring::Instance;
//!
//! // A cycle of five nodes, which has no triangle but needs three colours.
//! let graph = Graph::from_edges(5, &[0, 1, 2, 3, 4], &[1, 2, 3, 4, 0])?;
//! let limits = Limits { nodes: Some(0), ..Limits::default() };
//! let report = solve(&graph, limits);
//!
//! let Outcome::Feasible { solution: clique, bound: Some(bound) } = &report.outcome else { unreachable!() };
//! let colouring = bound.witness.as_ref().unwrap();
//! assert_eq!((clique.cost(), bound.value), (2, 3));
//! assert_eq!(Instance::new(&graph).check_colouring(&colouring.colours, colouring.colour_count), Ok(()));
//! assert_eq!(i64::from(colouring.colour_count), bound.value);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`bound`] returns the same bound and colouring without a search, for a caller that
//! prunes an outer search or screens instances by it.
//!
//! With the `proof` feature, `proof::solve` runs this solver and logs a VeriPB proof of
//! each of the steps above.
//!
//! # Sources
//!
//! - P. Prosser, Exact algorithms for maximum clique: a computational study,
//!   <https://arxiv.org/abs/1207.4616>, 2012. It compares MCQ, MCR, MCS and BBMC.
//! - P. San Segundo, D. Rodríguez-Losada and A. Jiménez, An exact bit-parallel algorithm
//!   for the maximum clique problem, Computers & Operations Research 38(2), 2011 (BBMC).
//! - E. Tomita, Y. Sutani, T. Higashi, S. Takahashi and M. Wakatsuki, A simple and faster
//!   branch-and-bound algorithm for finding a maximum clique, WALCOM 2010 (MCS).
//! - E. Tomita and T. Seki, An efficient branch-and-bound algorithm for finding a maximum
//!   clique, DMTCS 2003 (MCQ and its colour bound).
//! - D. W. Matula and L. L. Beck, Smallest-last ordering and clustering and graph coloring
//!   algorithms, Journal of the ACM 30(3), 1983 (the smallest-last order). Prosser's
//!   `minWidthOrder` gives the tie rule.

use std::collections::BTreeSet;
use std::ops::ControlFlow;
use std::time::Instant;

use campion_core::{Bound, Limits, Outcome, Report, Solution, Statistics};
use campion_graph::colouring::{self, Colouring};
use campion_graph::degeneracy::CoreDecomposition;
use campion_graph::{BitGraph, Graph, NodeId, SimpleGraph};

/// The report of a maximum clique solve. The witness is the colouring that proves the
/// bound, which an optimal solve that the search finishes does not have.
pub type CliqueReport = Report<i64, Vec<NodeId>, Option<Colouring>>;

/// Finds a maximum clique of `graph`, whose self-loops and parallel edges are inert.
///
/// The solution's nodes are in ascending order and its cost is their number. A finished
/// solve is optimal. A solve that `limits` stop is feasible with the best clique so far
/// and the colouring bound, as the [module](self#the-bound-and-its-witness) describes.
pub fn solve(graph: &Graph, limits: Limits) -> CliqueReport {
    solve_observed(graph, limits, &mut ())
}

/// Returns an upper bound on the size of a clique of `graph` without searching: the number
/// of colours of its DSATUR colouring, with that colouring as the witness, as the
/// [module](self#the-bound-and-its-witness) describes. It takes O(n log n + m) time for n
/// nodes and m edges, the cost of [`colouring::dsatur`].
pub fn bound(graph: &Graph) -> Bound<i64, Colouring> {
    let colouring = colouring::dsatur(graph);
    Bound {
        value: i64::from(colouring.colour_count),
        witness: colouring,
    }
}

/// [`solve`], which also tells `observer` each step that a proof must log.
pub(crate) fn solve_observed(graph: &Graph, limits: Limits, observer: &mut impl SearchObserver) -> CliqueReport {
    let start = Instant::now();
    let incumbent = colouring::greedy_clique(graph);
    observer.incumbent_found(&incumbent);
    let colouring = colouring::dsatur(graph);
    if incumbent.len() == colouring.colour_count as usize {
        observer.settled_by_colouring(&colouring);
        let statistics = Statistics {
            elapsed: start.elapsed(),
            ..Statistics::default()
        };
        return Report {
            outcome: Outcome::Optimal {
                solution: solution(incumbent),
                witness: Some(colouring),
            },
            statistics,
        };
    }

    let SearchOrder {
        kept: originals,
        dropped,
    } = search_order(graph, incumbent.len());
    let subgraph = BitGraph::from_induced(graph, &originals);
    observer.search_ordered(&dropped, &originals);
    let mut search = Search {
        graph: &subgraph,
        limits,
        start,
        statistics: Statistics::default(),
        clique: Vec::new(),
        best_size: incumbent.len(),
        improvement: None,
        observer,
    };
    let flow = search.expand(all_nodes(subgraph.node_count()));

    let best = match search.improvement {
        Some(clique) => clique.iter().map(|node| originals[node.index()]).collect(),
        None => incumbent,
    };
    let solution = solution(best);
    let outcome = match flow {
        ControlFlow::Continue(()) => Outcome::Optimal {
            solution,
            witness: None,
        },
        ControlFlow::Break(()) => Outcome::Feasible {
            solution,
            bound: Some(Bound {
                value: i64::from(colouring.colour_count),
                witness: Some(colouring),
            }),
        },
    };
    let mut statistics = search.statistics;
    statistics.elapsed = start.elapsed();
    Report { outcome, statistics }
}

/// The steps of a solve that a proof must log, in the order the solver takes them.
///
/// The nodes of [`incumbent_found`](Self::incumbent_found) are the graph's. The search
/// works on a renumbered graph, so the nodes of the later steps are positions in the
/// search order, which [`search_ordered`](Self::search_ordered) maps back.
pub(crate) trait SearchObserver {
    /// The greedy clique is the first incumbent.
    fn incumbent_found(&mut self, clique: &[NodeId]);

    /// The DSATUR colouring uses as many colours as the incumbent has nodes, which proves
    /// it optimal. No other step follows.
    fn settled_by_colouring(&mut self, colouring: &Colouring);

    /// The core numbers dropped the nodes `dropped`, in smallest-last order, and the search
    /// numbers the rest as `originals` lists them.
    fn search_ordered(&mut self, dropped: &[NodeId], originals: &[NodeId]);

    /// The search node's clique beats the incumbent.
    fn improved(&mut self, clique: &[NodeId]);

    /// The colours of `remaining`, the candidates left at the current search node, cannot
    /// extend its clique beyond the incumbent. `remaining` is in colouring order.
    fn pruned(&mut self, remaining: &[ColouredNode]);

    /// Every clique that extends `clique` has been searched.
    fn closed(&mut self, clique: &[NodeId]);
}

/// Observes nothing, so that a plain solve pays nothing.
impl SearchObserver for () {
    fn incumbent_found(&mut self, _clique: &[NodeId]) {}
    fn settled_by_colouring(&mut self, _colouring: &Colouring) {}
    fn search_ordered(&mut self, _dropped: &[NodeId], _originals: &[NodeId]) {}
    fn improved(&mut self, _clique: &[NodeId]) {}
    fn pruned(&mut self, _remaining: &[ColouredNode]) {}
    fn closed(&mut self, _clique: &[NodeId]) {}
}

/// The nodes of a graph split by the core numbers before the search.
struct SearchOrder {
    /// The nodes that a clique larger than the incumbent could hold, in the reverse of
    /// the smallest-last order.
    kept: Vec<NodeId>,
    /// The other nodes, in the smallest-last order.
    dropped: Vec<NodeId>,
}

/// Splits the nodes of `graph` into those that a clique of more than `incumbent_size`
/// nodes could hold and the rest.
fn search_order(graph: &Graph, incumbent_size: usize) -> SearchOrder {
    let cores = smallest_last(graph);
    // Core numbers never fall along the order, so the dropped nodes are a prefix of it.
    let dropped_count = cores
        .order
        .iter()
        .take_while(|node| (cores.core_numbers[node.index()] as usize) < incumbent_size)
        .count();
    let (dropped, kept) = cores.order.split_at(dropped_count);
    SearchOrder {
        kept: kept.iter().rev().copied().collect(),
        dropped: dropped.to_vec(),
    }
}

/// Returns the smallest-last order of `graph` with each node's core number.
///
/// The order removes the nodes one at a time, each time a node with the fewest distinct
/// neighbours among those left, other than itself, and the lowest id among equals. A
/// node's core number is the largest such count at removal up to and including its own,
/// so core numbers never fall along the order. The nodes with core numbers below k are
/// therefore a prefix of it, and the rest is the smallest-last order of the k-core.
///
/// [`core_decomposition`](campion_graph::degeneracy::core_decomposition) gives the same
/// core numbers, but among the nodes of one core number it need not remove the one with
/// the fewest neighbours left. This takes O((n + m) log n) time for n nodes and m edges.
fn smallest_last(graph: &Graph) -> CoreDecomposition {
    let simple = SimpleGraph::new(graph);
    let nodes = (0..graph.node_count()).map(NodeId::new);
    let mut degrees: Vec<u32> = nodes.clone().map(|node| simple.degree(node)).collect();
    let mut remaining: BTreeSet<(u32, NodeId)> = nodes.map(|node| (degrees[node.index()], node)).collect();

    let mut core_numbers = vec![0; graph.node_count() as usize];
    let mut order = Vec::with_capacity(graph.node_count() as usize);
    let mut degeneracy = 0;
    while let Some((degree, node)) = remaining.pop_first() {
        degeneracy = degeneracy.max(degree);
        core_numbers[node.index()] = degeneracy;
        order.push(node);
        for &neighbour in simple.neighbours(node) {
            let degree = &mut degrees[neighbour.index()];
            // A neighbour removed earlier is no longer in `remaining`.
            if remaining.remove(&(*degree, neighbour)) {
                *degree -= 1;
                remaining.insert((*degree, neighbour));
            }
        }
    }
    CoreDecomposition {
        core_numbers,
        order,
        degeneracy,
    }
}

fn solution(mut clique: Vec<NodeId>) -> Solution<i64, Vec<NodeId>> {
    clique.sort_unstable();
    let size = clique.len() as i64;
    Solution::new(clique, size).expect("a clique size is finite")
}

/// The state of the branch and bound over the renumbered graph, whose node ids are
/// positions in the search order.
struct Search<'a, O> {
    graph: &'a BitGraph,
    limits: Limits,
    start: Instant,
    statistics: Statistics,
    /// The clique of the current search node. Each branch pushes its node and pops it
    /// again once its subtree closes.
    clique: Vec<NodeId>,
    /// The size of the best clique so far, the greedy clique or `improvement`.
    best_size: usize,
    /// The best clique the search has found, once it beats the greedy clique.
    improvement: Option<Vec<NodeId>>,
    observer: &'a mut O,
}

/// A candidate with its colour in the greedy colouring of a search node, counted from 1.
pub(crate) struct ColouredNode {
    pub(crate) node: NodeId,
    pub(crate) colour: usize,
}

impl<O: SearchObserver> Search<'_, O> {
    /// Searches the cliques that extend the current clique with nodes of `candidates`, all
    /// joined to every node of the clique. Breaks once a limit is reached.
    fn expand(&mut self, mut candidates: Vec<u64>) -> ControlFlow<()> {
        self.statistics.elapsed = self.start.elapsed();
        if self.limits.is_reached_by(&self.statistics) {
            return ControlFlow::Break(());
        }
        self.statistics.nodes += 1;
        if self.clique.len() > self.best_size {
            self.best_size = self.clique.len();
            self.improvement = Some(self.clique.clone());
            self.observer.improved(&self.clique);
        }

        let classes = self.colour_classes(&candidates);
        for (position, &ColouredNode { node, colour }) in classes.iter().enumerate().rev() {
            // Colour-bound prune: this candidate and those still to come use at most
            // `colour` colours, so they cannot extend the clique beyond the best size.
            if self.clique.len() + colour <= self.best_size {
                self.observer.pruned(&classes[..=position]);
                break;
            }
            let mut next = candidates.clone();
            self.graph.retain_neighbours(node, &mut next);
            self.clique.push(node);
            self.expand(next)?;
            self.clique.pop();
            // Closed subtree: every clique that holds `node` here has been searched, so
            // the later branches exclude it.
            remove(&mut candidates, node);
        }
        self.observer.closed(&self.clique);
        ControlFlow::Continue(())
    }

    /// Colours `candidates` greedily, one colour at a time from 1, each colour taking the
    /// lowest-numbered candidate left that is joined to none already in it. The nodes come
    /// in the order they were coloured, so colours never fall along the result.
    fn colour_classes(&self, candidates: &[u64]) -> Vec<ColouredNode> {
        let mut uncoloured = candidates.to_vec();
        let mut classes = Vec::new();
        let mut colour = 0;
        while !is_empty(&uncoloured) {
            colour += 1;
            let mut available = uncoloured.clone();
            while let Some(node) = first_node(&available) {
                remove(&mut uncoloured, node);
                remove(&mut available, node);
                remove_all(&mut available, self.graph.neighbourhood(node));
                classes.push(ColouredNode { node, colour });
            }
        }
        classes
    }
}

// Sets of nodes in the layout of `BitGraph`: node v at bit v % 64 of word v / 64.

/// Returns the set of every node of a graph of `node_count` nodes.
fn all_nodes(node_count: u32) -> Vec<u64> {
    let mut set = vec![u64::MAX; node_count.div_ceil(u64::BITS) as usize];
    // The bits from the node count up stay clear.
    let used_in_last = node_count % u64::BITS;
    if let Some(last) = set.last_mut()
        && used_in_last > 0
    {
        *last = (1 << used_in_last) - 1;
    }
    set
}

fn first_node(set: &[u64]) -> Option<NodeId> {
    let (index, word) = set.iter().enumerate().find(|&(_, &word)| word != 0)?;
    Some(NodeId::new(index as u32 * u64::BITS + word.trailing_zeros()))
}

fn remove(set: &mut [u64], node: NodeId) {
    set[node.index() / 64] &= !(1 << (node.index() % 64));
}

/// Removes from `set` every node of `removed`.
fn remove_all(set: &mut [u64], removed: &[u64]) {
    for (members, gone) in set.iter_mut().zip(removed) {
        *members &= !gone;
    }
}

fn is_empty(set: &[u64]) -> bool {
    set.iter().all(|&word| word == 0)
}

#[cfg(test)]
mod tests {
    use campion_graph::degeneracy::{self, core_decomposition};
    use campion_testkit::property_config;
    use proptest::prelude::*;

    use super::*;

    fn nodes(ids: &[u32]) -> Vec<NodeId> {
        ids.iter().copied().map(NodeId::new).collect()
    }

    /// The 4-cycle 0-2-1-3-0, where every node has core number 2.
    #[test]
    fn the_order_removes_a_node_with_the_fewest_neighbours_left() {
        let graph = Graph::from_edges(4, &[0, 0, 1, 1], &[2, 3, 2, 3]).unwrap();

        // Node 0 goes first, as the lowest id. Then nodes 2 and 3 have one neighbour left,
        // and node 1 has two.
        assert_eq!(smallest_last(&graph).order, nodes(&[0, 2, 1, 3]));
        let SearchOrder { kept, dropped } = search_order(&graph, 0);
        assert_eq!((kept, dropped), (nodes(&[3, 1, 2, 0]), vec![]));
        // The peeling of `core_decomposition` removes node 2 while it has two neighbours
        // left, so it is not a smallest-last order.
        assert_eq!(core_decomposition(&graph).order, nodes(&[3, 2, 1, 0]));
    }

    /// Multigraphs with self-loops and parallel edges, dense enough for cores of several
    /// sizes.
    fn multigraphs() -> impl Strategy<Value = Graph> {
        (1..=20_u32).prop_flat_map(|nodes| {
            prop::collection::vec((0..nodes, 0..nodes), 0..=60).prop_map(move |pairs| {
                let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.into_iter().unzip();
                Graph::from_edges(nodes, &sources, &targets).unwrap()
            })
        })
    }

    proptest! {
        #![proptest_config(property_config())]

        #[test]
        fn the_order_is_smallest_last_and_splits_by_core_number(graph in multigraphs(), incumbent_size in 0..8_usize) {
            let found = smallest_last(&graph);

            let simple = SimpleGraph::new(&graph);
            let mut removed = vec![false; graph.node_count() as usize];
            for &node in &found.order {
                let degree_left = |node: NodeId| {
                    simple.neighbours(node).iter().filter(|neighbour| !removed[neighbour.index()]).count()
                };
                let least = (0..graph.node_count())
                    .map(NodeId::new)
                    .filter(|other| !removed[other.index()])
                    .min_by_key(|&other| (degree_left(other), other));
                prop_assert_eq!(Some(node), least);
                removed[node.index()] = true;
            }

            let checker = degeneracy::Instance::new(&graph);
            prop_assert_eq!(checker.check_decomposition(&found.core_numbers, &found.order, found.degeneracy), Ok(()));
            prop_assert_eq!(&found.core_numbers, &core_decomposition(&graph).core_numbers);

            let SearchOrder { kept, dropped } = search_order(&graph, incumbent_size);
            let below = |node: &&NodeId| (found.core_numbers[node.index()] as usize) < incumbent_size;
            let expected_dropped: Vec<NodeId> = found.order.iter().take_while(below).copied().collect();
            let expected_kept: Vec<NodeId> = found.order[expected_dropped.len()..].iter().rev().copied().collect();
            prop_assert_eq!(dropped, expected_dropped);
            prop_assert_eq!(kept, expected_kept);
        }
    }
}
