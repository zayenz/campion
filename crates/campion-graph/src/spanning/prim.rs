use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::Cost;

use super::{Forest, ForestError, Instance, checked_total, forest_of};
use crate::{ArcId, FourAryHeap, Graph, NodeId};

/// Finds the minimum spanning forest of `graph` with Prim's algorithm, as the
/// [module documentation](super) describes. `weights` has one weight per edge,
/// indexed by [`EdgeId`](crate::EdgeId).
///
/// It returns exactly what
/// [`minimum_spanning_forest`](super::minimum_spanning_forest) returns. It grows
/// one tree per component from the component's lowest node, each time taking the
/// least edge that leaves the tree.
///
/// This takes O(m log m) time for m edges, on a [`FourAryHeap`] that holds at most
/// one entry per edge.
///
/// ```
/// use campion_graph::spanning::prim;
/// use campion_graph::{EdgeId, Graph};
///
/// let triangle = Graph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
///
/// let forest = prim(&triangle, &[4_i64, 1, 2])?;
///
/// assert_eq!(forest.edges, [EdgeId::new(1), EdgeId::new(2)]);
/// assert_eq!(forest.weight, 3);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn prim<C: Cost + Copy>(graph: &Graph, weights: &[C]) -> Result<Forest<C>, ForestError> {
    let mut frontier = Frontier::new(Instance::new(graph, weights)?);
    let mut edges = Vec::new();
    for root in (0..graph.node_count()).map(NodeId::new) {
        if frontier.has_reached(root) {
            continue;
        }
        frontier.reach(root);
        while let Some(arc) = frontier.pop_leaving_arc() {
            edges.push(arc.edge());
            frontier.reach(graph.head(arc));
        }
    }
    forest_of(edges, weights)
}

/// The nodes reached so far and the arcs that may leave them.
struct Frontier<'a, C> {
    instance: Instance<'a, C>,
    reached: Vec<bool>,
    // Only the first end of an edge to be reached pushes one of its arcs, so an
    // edge has at most one arc here. Arc ids then order ties as edge ids do, and
    // the entries follow the (cost, edge id) tie rule.
    arcs: FourAryHeap<(C, ArcId)>,
}

impl<'a, C: Cost + Copy> Frontier<'a, C> {
    fn new(instance: Instance<'a, C>) -> Self {
        Self {
            instance,
            reached: vec![false; instance.graph.node_count() as usize],
            arcs: FourAryHeap::new(),
        }
    }

    fn has_reached(&self, node: NodeId) -> bool {
        self.reached[node.index()]
    }

    /// Marks `node` as reached and adds its finite arcs to unreached nodes, which
    /// leaves out self-loops.
    fn reach(&mut self, node: NodeId) {
        self.reached[node.index()] = true;
        let Instance { graph, weights } = self.instance;
        for &arc in graph.arcs(node) {
            let weight = weights[arc.edge().index()];
            if !self.has_reached(graph.head(arc)) && !weight.is_infinite() {
                self.arcs.push((weight, arc));
            }
        }
    }

    /// Removes the least arc that still leaves the reached nodes, discarding the
    /// stale arcs before it.
    fn pop_leaving_arc(&mut self) -> Option<ArcId> {
        while let Some((_, arc)) = self.arcs.pop() {
            if !self.has_reached(self.instance.graph.head(arc)) {
                return Some(arc);
            }
        }
        None
    }
}

/// A minimum spanning forest of a cost matrix, which has no edge ids.
#[derive(Debug, Clone, PartialEq)]
pub struct ParentForest<C> {
    /// Each node's parent, indexed by [`NodeId`], or `None` for the root of a
    /// tree. The root of a tree is its lowest node.
    pub parents: Vec<Option<NodeId>>,
    /// The total cost of the edges from each node to its parent, summed in node
    /// order.
    pub weight: C,
}

/// Finds a minimum spanning forest of a complete graph with the O(n²) form of
/// Prim's algorithm. This suits dense graphs, because it needs no [`Graph`], no
/// heap and no sorting.
///
/// `costs` is a symmetric row-major `node_count × node_count` matrix, so the cost
/// between nodes `a` and `b` is `costs[a * node_count + b]`. An infinite cost
/// forbids its pair, as an infinite weight does in a [`Graph`], so the result is a
/// forest. The diagonal is ignored, like a self-loop, but it must be valid too.
///
/// There are no edge ids to break ties with, so the (cost, edge id) rule does not
/// apply. A node's parent is the first reached of its cheapest neighbours, and the
/// next node is the lowest of the cheapest. The result repeats, but among tied
/// forests it can differ from what the algorithms with edge ids return.
///
/// ```
/// use campion_graph::NodeId;
/// use campion_graph::spanning::dense_prim;
///
/// let costs = [
///     0_i64, 4, 2, //
///     4, 0, 1, //
///     2, 1, 0,
/// ];
///
/// let forest = dense_prim(3, &costs)?;
///
/// assert_eq!(forest.parents, [None, Some(NodeId::new(2)), Some(NodeId::new(0))]);
/// assert_eq!(forest.weight, 3);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn dense_prim<C: Cost + Copy>(node_count: u32, costs: &[C]) -> Result<ParentForest<C>, DenseForestError> {
    validate_matrix(node_count, costs)?;
    let nodes = node_count as usize;
    let mut reached = vec![false; nodes];
    let mut cheapest = vec![C::INFINITY; nodes];
    let mut parents = vec![None; nodes];

    for _ in 0..nodes {
        // A node that nothing has reached has no parent, so it starts a new tree.
        let next = (0..nodes)
            .filter(|&node| !reached[node])
            .reduce(|lowest, node| {
                if cheapest[node] < cheapest[lowest] {
                    node
                } else {
                    lowest
                }
            })
            .expect("each round reaches one of the nodes");
        reached[next] = true;
        for (node, &cost) in costs[next * nodes..][..nodes].iter().enumerate() {
            if !reached[node] && cost < cheapest[node] {
                cheapest[node] = cost;
                parents[node] = Some(NodeId::new(next as u32));
            }
        }
    }

    let tree_costs = (0..nodes)
        .filter(|&node| parents[node].is_some())
        .map(|node| cheapest[node]);
    let weight = checked_total(tree_costs).ok_or(DenseForestError::Overflow)?;
    Ok(ParentForest { parents, weight })
}

fn validate_matrix<C: Cost + Copy>(node_count: u32, costs: &[C]) -> Result<(), DenseForestError> {
    if costs.len() as u64 != u64::from(node_count) * u64::from(node_count) {
        return Err(DenseForestError::CostCount {
            nodes: node_count,
            costs: costs.len(),
        });
    }
    let nodes = node_count as usize;
    let pair = |position: usize| {
        (
            NodeId::new((position / nodes) as u32),
            NodeId::new((position % nodes) as u32),
        )
    };
    if let Some(position) = costs.iter().position(|cost| !cost.is_valid()) {
        let (first, second) = pair(position);
        return Err(DenseForestError::InvalidCost { first, second });
    }
    let is_mirrored = |position: usize| {
        let (first, second) = pair(position);
        costs[position] == costs[second.index() * nodes + first.index()]
    };
    if let Some(position) = (0..costs.len()).find(|&position| !is_mirrored(position)) {
        let (first, second) = pair(position);
        return Err(DenseForestError::Asymmetric { first, second });
    }
    Ok(())
}

/// The reason [`dense_prim`] could not compute a forest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DenseForestError {
    /// The slice does not have `nodes × nodes` costs.
    CostCount { nodes: u32, costs: usize },
    /// The cost from `first` to `second` is NaN or negative infinity.
    InvalidCost { first: NodeId, second: NodeId },
    /// The costs from `first` to `second` and back differ.
    Asymmetric { first: NodeId, second: NodeId },
    /// The total weight does not fit in the cost type, as the
    /// [module documentation](super#totals) describes.
    Overflow,
}

impl Display for DenseForestError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::CostCount { nodes, costs } => {
                write!(formatter, "{nodes} nodes need {nodes} × {nodes} costs, not {costs}")
            }
            Self::InvalidCost { first, second } => write!(
                formatter,
                "the cost from node {} to node {} is invalid",
                first.index(),
                second.index()
            ),
            Self::Asymmetric { first, second } => write!(
                formatter,
                "the costs between nodes {} and {} differ by direction",
                first.index(),
                second.index()
            ),
            Self::Overflow => write!(formatter, "the total weight overflows the cost type"),
        }
    }
}

impl Error for DenseForestError {}
