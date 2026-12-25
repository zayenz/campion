//! The oracles of the crate, which the algorithms and their checkers are compared with.
//!
//! [`shortest_distances`] tries every simple path, so it serves on small instances:
//!
//! ```
//! use campion_graph::{Digraph, NodeId};
//! use campion_path_search::brute_force::shortest_distances;
//! use campion_path_search::single_source::Instance;
//!
//! let graph = Digraph::from_edges(3, &[0, 0, 1], &[2, 1, 2])?;
//! let instance = Instance::directed(&graph, &[10_i64, 1, 1], NodeId::new(0))?;
//!
//! assert_eq!(shortest_distances(&instance)?, [0, 1, 2]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`minimum_cycle_mean`] is Karp's characterisation of the least mean of a cycle, which
//! shares nothing with Howard's policy iteration in
//! [`min_mean_cycle`], and takes O(nm) time.
//!
//! [`minimum_cycle_ratio`] tries every simple cycle, so it serves on small digraphs, where
//! it checks [`min_ratio_cycle`]: Karp's theorem holds for unit times only.
//!
//! [`girth`] and [`directed_girth`] try every simple cycle, so they serve on small graphs,
//! where they check [`girth`](crate::girth).
//!
//! [`shortest_simple_paths`] tries every simple path between two nodes, so it serves on
//! small instances, where it checks [`yen`](crate::yen).

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::ops::ControlFlow;

use campion_core::Cost;
use campion_graph::cycles::simple_cycles;
use campion_graph::{Digraph, EdgeId, Graph, NodeId};

use crate::min_mean_cycle::{self, Mean};
use crate::min_ratio_cycle::{self, Ratio};
use crate::single_source::Instance;
use crate::yen::SimplePath;

/// The most arcs that [`shortest_distances`] agrees to examine.
pub const MAX_PATH_STEPS: u64 = 1 << 20;

/// Finds the distance from the instance's source to every node by enumerating every
/// simple path from the source, with the meaning of
/// [`single_source`](crate::single_source): infinity for a node the source cannot reach,
/// and an infinite weight makes its edge absent.
///
/// It sums each path from the source in path order, as the searches do, so on `f64` its
/// distances agree exactly with those of a search that returns shortest paths. It keeps
/// the least sum per node
/// and never prunes a path by the best sum found so far, so it shares nothing else with
/// the searches. The [range rule](crate::single_source#range) of the instance keeps every
/// sum finite.
///
/// An arc from the end of a path back to a node on it closes a cycle, and every simple
/// cycle that the source reaches is closed this way. The cycle is negative when the sum
/// along the path plus the arc's weight is below the sum of the path up to that node, and
/// it then returns [`BruteForceError::NegativeCycle`], because no shortest paths exist.
/// On `i64` that comparison is exact, so the error proves a negative cycle and its
/// absence proves there is none. On `f64` it is made in the arithmetic of `f64`, as a
/// search relaxes an arc, so neither holds exactly: rounding can make a cycle of zero or
/// positive total weight look negative, or hide a negative one, and the cycle's own sum
/// from zero, which [`Instance::check_negative_cycle`] takes, can disagree with the
/// comparison. Its verdict can then differ from that of
/// [`bellman_ford`](crate::bellman_ford), which may return
/// [`Rounding`](crate::bellman_ford::Rounding) instead. With integer weights and kW at
/// most 2⁵³, as [`single_source`](crate::single_source#f64) defines them, every sum is
/// exact and it behaves as on `i64`.
///
/// Each arc examined is a step. Beyond [`MAX_PATH_STEPS`] steps it returns
/// [`BruteForceError::TooManyPathSteps`].
pub fn shortest_distances<C: Cost + Copy>(instance: &Instance<'_, C>) -> Result<Vec<C>, BruteForceError> {
    let network = instance.network();
    let weights = instance.weights();
    let source = instance.source();
    let nodes = network.node_count() as usize;
    let mut distances = vec![C::INFINITY; nodes];
    // Where each node on the current path sits in `frames`.
    let mut path_positions: Vec<Option<usize>> = vec![None; nodes];
    distances[source.index()] = C::ZERO;
    path_positions[source.index()] = Some(0);
    let mut frames = vec![Frame {
        node: source,
        next_arc: 0,
        distance: C::ZERO,
    }];
    let mut steps = 0_u64;
    while let Some(frame) = frames.last_mut() {
        let Some(&arc) = network.search_arcs(frame.node).get(frame.next_arc) else {
            path_positions[frame.node.index()] = None;
            frames.pop();
            continue;
        };
        frame.next_arc += 1;
        let path_sum = frame.distance;
        steps += 1;
        if steps > MAX_PATH_STEPS {
            return Err(BruteForceError::TooManyPathSteps);
        }
        let weight = weights[arc.edge().index()];
        if weight.is_infinite() {
            continue;
        }
        let head = network.head(arc);
        let distance = path_sum.plus(weight);
        if let Some(position) = path_positions[head.index()] {
            if distance < frames[position].distance {
                return Err(BruteForceError::NegativeCycle);
            }
            continue;
        }
        if distance < distances[head.index()] {
            distances[head.index()] = distance;
        }
        path_positions[head.index()] = Some(frames.len());
        frames.push(Frame {
            node: head,
            next_arc: 0,
            distance,
        });
    }
    Ok(distances)
}

/// Finds the first `count` simple paths from the instance's source to `target`, which
/// must be a node, in the [order of `yen`](crate::yen#order), or all of them if there are
/// fewer, by enumerating every simple path from the source to `target`.
///
/// It sorts them by an explicit key rather than by [`SimplePath`]'s [`Ord`], so it shares
/// nothing with the algorithm. An infinite weight makes its edge absent, and the weights
/// may be negative. Each arc examined is a step. Beyond [`MAX_PATH_STEPS`] steps it returns
/// [`BruteForceError::TooManyPathSteps`].
pub fn shortest_simple_paths(
    instance: &Instance<'_, i64>,
    target: NodeId,
    count: usize,
) -> Result<Vec<SimplePath>, BruteForceError> {
    let network = instance.network();
    let weights = instance.weights();
    let mut paths = Vec::new();
    let mut on_path = vec![false; network.node_count() as usize];
    // The edge by which the path reached each frame's node, `None` for the source.
    let mut edges: Vec<EdgeId> = Vec::new();
    let mut frames = vec![Frame {
        node: instance.source(),
        next_arc: 0,
        distance: 0,
    }];
    on_path[instance.source().index()] = true;
    if instance.source() == target {
        frames.clear();
        paths.push(SimplePath {
            length: 0,
            edges: Vec::new(),
        });
    }
    let mut steps = 0_u64;
    while let Some(frame) = frames.last_mut() {
        let Some(&arc) = network.search_arcs(frame.node).get(frame.next_arc) else {
            on_path[frame.node.index()] = false;
            frames.pop();
            edges.pop();
            continue;
        };
        frame.next_arc += 1;
        let length = frame.distance;
        steps += 1;
        if steps > MAX_PATH_STEPS {
            return Err(BruteForceError::TooManyPathSteps);
        }
        let weight = weights[arc.edge().index()];
        let head = network.head(arc);
        if weight == i64::MAX || on_path[head.index()] {
            continue;
        }
        if head == target {
            let mut path = edges.clone();
            path.push(arc.edge());
            paths.push(SimplePath {
                length: length + weight,
                edges: path,
            });
            continue;
        }
        on_path[head.index()] = true;
        edges.push(arc.edge());
        frames.push(Frame {
            node: head,
            next_arc: 0,
            distance: length + weight,
        });
    }
    paths.sort_by_key(|path| (path.length, path.edges.len(), path.edges.clone()));
    paths.truncate(count);
    Ok(paths)
}

/// Finds the least mean of a cycle of edges of finite weight in the instance by Karp's
/// theorem, or `None` if they close no cycle.
///
/// Let D_k(v) be the least weight of a walk of exactly k arcs that ends at v, starting
/// anywhere, so that D_0 is zero everywhere. Karp proved that the least mean is the least,
/// over the nodes v with a walk of n arcs, of the greatest (D_n(v) − D_k(v)) / (n − k)
/// over the k below n with a walk of k arcs. A walk of n arcs exists only if there is a
/// cycle. The search computes each D_k from the one before, in O(m) time, once to reach
/// D_n and again to compare every D_k with it, so it takes O(nm) time and O(n) space.
/// Every D_k is a sum of at most n weights, so the instance's range rule keeps it, and each
/// difference, in range.
///
/// - R. M. Karp, A characterization of the minimum cycle mean in a digraph, Discrete
///   Mathematics 23, 1978.
pub fn minimum_cycle_mean(instance: &min_mean_cycle::Instance<'_>) -> Option<Mean> {
    let nodes = instance.graph().node_count();
    let mut walks = vec![Some(0); nodes as usize];
    for _ in 0..nodes {
        walks = longer_walks(instance, &walks);
    }
    let longest = walks;
    let mut greatest: Vec<Option<Mean>> = vec![None; nodes as usize];
    let mut walks = vec![Some(0); nodes as usize];
    for arcs in 0..nodes {
        for (node, (&longest, &shorter)) in longest.iter().zip(&walks).enumerate() {
            let (Some(longest), Some(shorter)) = (longest, shorter) else {
                continue;
            };
            let mean = Mean::new(longest - shorter, nodes - arcs).expect("k is below n");
            greatest[node] = greatest[node].max(Some(mean));
        }
        walks = longer_walks(instance, &walks);
    }
    greatest.into_iter().flatten().min()
}

/// Returns D_{k+1} from `walks`, D_k, as [`minimum_cycle_mean`] defines them: per node,
/// the least weight of a walk one arc longer, or `None` if there is none.
fn longer_walks(instance: &min_mean_cycle::Instance<'_>, walks: &[Option<i64>]) -> Vec<Option<i64>> {
    let mut longer: Vec<Option<i64>> = vec![None; walks.len()];
    for (&[from, to], &weight) in instance.graph().edges().iter().zip(instance.weights()) {
        let Some(walk) = walks[from.index()] else { continue };
        if weight == i64::MAX {
            continue;
        }
        let candidate = walk + weight;
        if longer[to.index()].is_none_or(|least| candidate < least) {
            longer[to.index()] = Some(candidate);
        }
    }
    longer
}

/// Finds the least ratio of a cycle of edges of finite weight in the instance, its total
/// weight over its total time, by enumerating every simple cycle of the digraph with
/// [`simple_cycles`], or `None` if they close no cycle.
///
/// Every cycle has a simple cycle of no greater ratio among those it is made of, so the
/// least over simple cycles is the least of all. A digraph can have exponentially many
/// simple cycles, so this serves on small instances only. The instance has no cycle of
/// zero total time, and its range rule keeps each sum in range.
pub fn minimum_cycle_ratio(instance: &min_ratio_cycle::Instance<'_>) -> Option<Ratio> {
    let (weights, times) = (instance.weights(), instance.times());
    let mut least: Option<Ratio> = None;
    let ControlFlow::Continue(()) = simple_cycles(instance.graph(), |cycle| {
        if cycle.iter().all(|edge| weights[edge.index()] != i64::MAX) {
            let weight = cycle.iter().map(|edge| weights[edge.index()]).sum();
            let time = cycle.iter().map(|edge| times[edge.index()]).sum();
            let ratio = Ratio::new(weight, time).expect("the instance has no cycle of zero total time");
            least = Some(least.map_or(ratio, |least| least.min(ratio)));
        }
        ControlFlow::<()>::Continue(())
    }) else {
        unreachable!("the visit never stops");
    };
    least
}

/// Finds the girth of `graph`, the number of edges of a shortest cycle that reuses no
/// edge, as [`girth`](crate::girth#cycles) defines it, or `None` if it has no cycle.
///
/// It enumerates with [`simple_cycles`] the cycles of a digraph with an arc each way per
/// edge, and one per self-loop, leaving out the cycles of two arcs of one edge. So it
/// serves on small graphs only.
pub fn girth(graph: &Graph) -> Option<usize> {
    let mut owners: Vec<EdgeId> = Vec::new();
    let (mut sources, mut targets) = (Vec::new(), Vec::new());
    for (position, &[first, second]) in graph.edges().iter().enumerate() {
        let edge = EdgeId::new(position as u32);
        let directions: &[[NodeId; 2]] = if first == second {
            &[[first, second]]
        } else {
            &[[first, second], [second, first]]
        };
        for &[from, to] in directions {
            owners.push(edge);
            sources.push(from.index() as u32);
            targets.push(to.index() as u32);
        }
    }
    let arcs = Digraph::from_edges(graph.node_count(), &sources, &targets).expect("the ends come from a graph");
    shortest_simple_cycle(
        &arcs,
        |cycle| !matches!(cycle, [there, back] if owners[there.index()] == owners[back.index()]),
    )
}

/// Finds the girth of `graph`, the number of edges of a shortest cycle, or `None` if it
/// has no cycle, by enumerating every simple cycle with [`simple_cycles`]. So it serves
/// on small digraphs only.
pub fn directed_girth(graph: &Digraph) -> Option<usize> {
    shortest_simple_cycle(graph, |_| true)
}

/// Returns the number of edges of the shortest simple cycle of `graph` that `is_cycle`
/// accepts, or `None` if it accepts none.
fn shortest_simple_cycle(graph: &Digraph, is_cycle: impl Fn(&[EdgeId]) -> bool) -> Option<usize> {
    let mut shortest: Option<usize> = None;
    let ControlFlow::Continue(()) = simple_cycles(graph, |cycle| {
        if is_cycle(cycle) {
            shortest = Some(shortest.map_or(cycle.len(), |shortest| shortest.min(cycle.len())));
        }
        ControlFlow::<()>::Continue(())
    }) else {
        unreachable!("the visit never stops");
    };
    shortest
}

/// The end of the current path, with the position in its search arcs of the next arc to
/// try and the sum of the path so far.
struct Frame<C> {
    node: NodeId,
    next_arc: usize,
    distance: C,
}

/// The reason an oracle gave no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BruteForceError {
    /// The enumeration would examine more than [`MAX_PATH_STEPS`] arcs.
    TooManyPathSteps,
    /// The source reaches a cycle of negative total weight, so no shortest paths exist. On
    /// `f64` that holds in its arithmetic only, as [`shortest_distances`] says.
    NegativeCycle,
}

impl Display for BruteForceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyPathSteps => write!(formatter, "the paths need more than {MAX_PATH_STEPS} steps"),
            Self::NegativeCycle => write!(formatter, "the source reaches a negative cycle"),
        }
    }
}

impl Error for BruteForceError {}
