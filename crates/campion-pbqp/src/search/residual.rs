//! The residual problem R of a stable root: what the reductions left, which
//! root passes such as improving substitutions and bucket elimination read.

use campion_core::Cost;

use crate::model::NodeId;
use crate::working::{AtFirst, Observer, Side, WorkingGraph};

/// The residual problem R: the nodes that no reduction eliminated, in id
/// order, with their live options, reparametrised unary costs and the
/// reparametrised costs of the edges between them. Options are numbered by
/// their place among their node's live options, and nodes by their place in
/// `nodes`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Residual<C> {
    pub(crate) nodes: Vec<NodeId>,
    /// Each node's live options, ascending.
    pub(crate) options: Vec<Vec<usize>>,
    /// c̃ of each node's live options.
    pub(crate) unary: Vec<Vec<C>>,
    /// The edges, ordered by their endpoints, the lower first.
    pub(crate) edges: Vec<ResidualEdge<C>>,
}

/// An edge of R between the nodes at `first` < `second`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ResidualEdge<C> {
    pub(crate) first: usize,
    pub(crate) second: usize,
    /// C̃, a row for each option of `first` and a column for each of
    /// `second`.
    pub(crate) costs: Vec<C>,
}

impl<C> ResidualEdge<C> {
    pub(crate) fn cols(&self, residual: &Residual<C>) -> usize {
        residual.options[self.second].len()
    }
}

impl<C: Cost> Residual<C> {
    /// Returns R of the root in `graph`.
    pub(crate) fn of_graph<Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>) -> Self {
        let nodes: Vec<NodeId> = (0..graph.node_count())
            .map(NodeId::new)
            .filter(|&node| !graph.is_eliminated(node))
            .collect();
        let mut positions = vec![usize::MAX; graph.node_count()];
        for (position, node) in nodes.iter().enumerate() {
            positions[node.index()] = position;
        }
        let options: Vec<Vec<usize>> = nodes.iter().map(|&node| graph.domain(node).iter().collect()).collect();
        let unary = nodes
            .iter()
            .zip(&options)
            .map(|(&node, options)| options.iter().map(|&option| graph.unary_cost(node, option)).collect())
            .collect();
        let mut edges: Vec<ResidualEdge<C>> = Vec::new();
        for (first, &node) in nodes.iter().enumerate() {
            for entry in graph.adjacent(node).iter().filter(|entry| entry.side == Side::First) {
                let second = positions[entry.neighbour.index()];
                let matrix = graph.reparametrised::<AtFirst>(entry.edge);
                let costs = options[first]
                    .iter()
                    .flat_map(|&own| options[second].iter().map(move |&other| (own, other)))
                    .map(|(own, other)| matrix.cost(own, other))
                    .collect();
                edges.push(ResidualEdge { first, second, costs });
            }
        }
        edges.sort_by_key(|edge| (edge.first, edge.second));
        Self {
            nodes,
            options,
            unary,
            edges,
        }
    }
}
