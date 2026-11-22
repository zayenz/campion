//! The reader of OR-Library p-median files, whose layout the
//! [parent module](super#p-median-files) describes.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::Graph;
use campion_path_search::all_pairs::{AllPairsError, Instance, ShortestPathsOutcome};
use campion_path_search::floyd_warshall;
use campion_path_search::single_source::PathError;
use gecode_iris::{Data, Params, iris};

use super::layout_failure;
use crate::dissimilarity::Dissimilarity;

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "campion-pmed";

/// A p-median problem as an OR-Library file gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct Pmed {
    /// The shortest distances between the nodes of the file's graph, node 1 of the file
    /// being object 0. The matrix is metric.
    pub dissimilarity: Dissimilarity<i64>,
    /// p, the number of medians to choose, which is at least one and at most the number of
    /// objects.
    pub medians: usize,
}

/// Reads an OR-Library p-median file, as the [module documentation](super#p-median-files)
/// describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read_pmed(input: &[u8]) -> Result<Pmed, PmedError> {
    let spec = iris!(file = "formats/pmed.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(|failure| {
        let (line, message) = layout_failure(&failure);
        PmedError::Layout { line, message }
    })?;
    let objects = int(&data, "node_count") as usize;
    let edges = last_weights(&data);
    let distances = shortest_distances(objects, &edges)?;
    if let Some(position) = distances.iter().position(|distance| *distance == i64::MAX) {
        return Err(PmedError::Disconnected {
            first: position / objects,
            second: position % objects,
        });
    }
    let dissimilarity = Dissimilarity::from_square(&distances, objects)
        .expect("the shortest distances of an undirected graph with weights of at least zero are a dissimilarity");
    Ok(Pmed {
        dissimilarity: dissimilarity.declare_metric(),
        medians: int(&data, "medians") as usize,
    })
}

/// Returns the weight of each edge of the file, keyed by its ends as zero-based node
/// indices, lower first. A repeated edge, in either direction, keeps its last weight.
fn last_weights(data: &Data) -> BTreeMap<[u32; 2], i64> {
    let firsts = column(data, "first");
    let seconds = column(data, "second");
    let weights = column(data, "weight");
    let mut edges = BTreeMap::new();
    for ((&first, &second), &weight) in firsts.iter().zip(seconds).zip(weights) {
        // The spec has checked that both ends are in 1..=node_count, below 2^28.
        let (first, second) = (first as u32 - 1, second as u32 - 1);
        edges.insert([first.min(second), first.max(second)], weight);
    }
    edges
}

/// Returns the row-major `objects` × `objects` matrix of shortest distances along
/// `edges`, with `i64::MAX` for a pair that no path joins.
fn shortest_distances(objects: usize, edges: &BTreeMap<[u32; 2], i64>) -> Result<Vec<i64>, PmedError> {
    let (sources, targets): (Vec<u32>, Vec<u32>) = edges.keys().map(|&[first, second]| (first, second)).unzip();
    let weights: Vec<i64> = edges.values().copied().collect();
    // The spec has bounded the node count by 2^28.
    let graph = Graph::from_edges(objects as u32, &sources, &targets)
        .expect("the spec has checked the ends, and the edges are fewer than 2^31");
    let instance = Instance::undirected(&graph, &weights).map_err(|error| match error {
        PathError::Overflow => PmedError::WeightOutOfRange,
        other => unreachable!("there is a valid weight per edge, but {other}"),
    })?;
    match floyd_warshall::shortest_paths(&instance) {
        Ok(ShortestPathsOutcome::Optimal(paths)) => Ok(paths.distances),
        Ok(ShortestPathsOutcome::Infeasible { .. }) => {
            unreachable!("weights of at least zero leave no negative cycle")
        }
        Err(AllPairsError::TooLarge { .. }) => Err(PmedError::TooLarge { objects }),
        Err(AllPairsError::Rounding) => unreachable!("`i64` sums do not round"),
    }
}

fn int(data: &Data, name: &str) -> i64 {
    data.int(name).expect("the spec defines this integer")
}

/// Returns the integer `name` of every edge line, which is empty for a file with no edge.
fn column<'a>(data: &'a Data, name: &str) -> &'a [i64] {
    data.ints(name, &[]).unwrap_or_default()
}

/// The reason a p-median file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PmedError {
    /// The file does not have the layout of the format. The line is counted from one, and
    /// is `None` for a problem with the file as a whole.
    Layout { line: Option<usize>, message: String },
    /// The weights are too large for the shortest distances to stay clear of overflow.
    WeightOutOfRange,
    /// The matrices of the shortest paths between `objects` nodes do not fit in memory.
    TooLarge { objects: usize },
    /// No path joins objects `first` and `second`, nodes `first` + 1 and `second` + 1 of
    /// the file, so they have no distance.
    Disconnected { first: usize, second: usize },
}

impl Display for PmedError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Layout {
                line: Some(line),
                message,
            } => write!(formatter, "line {line}: {message}"),
            Self::Layout { line: None, message } => write!(formatter, "{message}"),
            Self::WeightOutOfRange => write!(formatter, "the edge weights are too large"),
            Self::TooLarge { objects } => {
                write!(
                    formatter,
                    "the shortest paths between {objects} nodes do not fit in memory"
                )
            }
            Self::Disconnected { first, second } => write!(
                formatter,
                "no path joins nodes {} and {} of the file",
                first + 1,
                second + 1
            ),
        }
    }
}

impl Error for PmedError {}
