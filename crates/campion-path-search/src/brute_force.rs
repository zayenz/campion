//! The exhaustive solvers of the crate, which are its oracles.
//!
//! They try every candidate answer, so the algorithms and their checkers can be compared
//! with them on small instances:
//!
//! ```
//! use campion_graph::{Digraph, NodeId};
//! use campion_path_search::brute_force::shortest_distances;
//! use campion_path_search::dijkstra::Instance;
//!
//! let graph = Digraph::from_edges(3, &[0, 0, 1], &[2, 1, 2])?;
//! let instance = Instance::directed(&graph, &[10, 1, 1], NodeId::new(0))?;
//!
//! assert_eq!(shortest_distances(&instance)?, [0, 1, 2]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::Cost;
use campion_graph::NodeId;

use crate::dijkstra::Instance;

/// The most arcs that [`shortest_distances`] agrees to examine.
pub const MAX_PATH_STEPS: u64 = 1 << 20;

/// Finds the distance from the instance's source to every node by enumerating every
/// simple path from the source, with the meaning of
/// [`dijkstra::shortest_paths`](crate::dijkstra::shortest_paths): infinity for a node the
/// source cannot reach, and an infinite weight makes its edge absent.
///
/// It sums each path from the source in path order, as the search does, so on `f64` the
/// two agree exactly. It keeps the least sum per node and never prunes a path by the best
/// sum found so far, so it shares nothing else with the search. The
/// [range rule](crate::dijkstra#range) of the instance keeps every sum finite.
///
/// Each arc examined is a step. Beyond [`MAX_PATH_STEPS`] steps it returns
/// [`BruteForceError::TooManyPathSteps`].
pub fn shortest_distances<C: Cost>(instance: &Instance<'_, C>) -> Result<Vec<C>, BruteForceError> {
    let network = instance.network();
    let weights = instance.weights();
    let source = instance.source();
    let nodes = network.node_count() as usize;
    let mut distances = vec![C::INFINITY; nodes];
    let mut is_on_path = vec![false; nodes];
    distances[source.index()] = C::ZERO;
    is_on_path[source.index()] = true;
    let mut frames = vec![Frame {
        node: source,
        next_arc: 0,
        distance: C::ZERO,
    }];
    let mut steps = 0_u64;
    while let Some(frame) = frames.last_mut() {
        let Some(&arc) = network.search_arcs(frame.node).get(frame.next_arc) else {
            is_on_path[frame.node.index()] = false;
            frames.pop();
            continue;
        };
        frame.next_arc += 1;
        steps += 1;
        if steps > MAX_PATH_STEPS {
            return Err(BruteForceError::TooManyPathSteps);
        }
        let weight = weights[arc.edge().index()];
        let head = network.head(arc);
        if weight.is_infinite() || is_on_path[head.index()] {
            continue;
        }
        let distance = frame.distance.plus(weight);
        if distance < distances[head.index()] {
            distances[head.index()] = distance;
        }
        is_on_path[head.index()] = true;
        frames.push(Frame {
            node: head,
            next_arc: 0,
            distance,
        });
    }
    Ok(distances)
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
}

impl Display for BruteForceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyPathSteps => write!(formatter, "the paths need more than {MAX_PATH_STEPS} steps"),
        }
    }
}

impl Error for BruteForceError {}
