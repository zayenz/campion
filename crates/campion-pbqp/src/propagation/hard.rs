//! Hard propagation: arc consistency on the ∞ entries of the edge matrices
//! and the unary costs.
//!
//! Δ is always finite, so an edge's forbidden pairs are the ∞ entries of its
//! normalised matrix, which never changes while the edge exists. That holds
//! for created edges too: their ∞ entries at dead options are never read for
//! a live one, because undo restores such an option only after releasing the
//! matrix. The class removes every option with an ∞ unary cost, and every
//! option that has no live option at finite cost across some live edge, with
//! the matching ∞ [`Reason`]. Its fixpoint is unique, so the order of its
//! steps affects only speed.

use campion_core::Cost;

use super::{PropagatorClass, Wipeout, Worklist, endpoint_at, endpoint_index};
use crate::bitset::Bitset;
use crate::model::NodeId;
use crate::reduction::remove_infinite_unary;
use crate::working::{AtFirst, AtSecond, GraphChange, GraphEdge, Observer, Orientation, Reason, Side, WorkingGraph};

/// The hard propagation class.
#[derive(Debug, Clone)]
pub(super) struct HardPropagation {
    /// Nodes whose options with an ∞ unary cost are still to be removed, or
    /// whose domain is still to be checked for a wipeout.
    nodes: Worklist,
    /// Edge endpoints whose node lost options since the other endpoint was
    /// last revised, numbered by [`endpoint_index`].
    endpoints: Worklist,
    /// The options a revision removes. It is sized for the largest domain when
    /// the class is created, so revisions never allocate.
    unsupported: Bitset,
}

impl HardPropagation {
    /// Queues every node that is not eliminated, and both endpoints of every
    /// live edge.
    pub(super) fn new<C: Cost, Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>) -> Self {
        let mut class = Self {
            nodes: Worklist::default(),
            endpoints: Worklist::default(),
            unsupported: Bitset::new(
                (0..graph.node_count())
                    .map(|index| graph.domain(NodeId::new(index)).len())
                    .max()
                    .unwrap_or(0),
            ),
        };
        for index in 0..graph.node_count() {
            if !graph.is_eliminated(NodeId::new(index)) {
                class.nodes.push(index);
            }
        }
        for index in 0..graph.edge_count() {
            let edge = GraphEdge::new(index);
            if graph.is_live(edge) {
                class.push_edge(edge);
            }
        }
        class
    }

    /// Queues both endpoints of `edge`.
    fn push_edge(&mut self, edge: GraphEdge) {
        self.endpoints.push(endpoint_index(edge, Side::First));
        self.endpoints.push(endpoint_index(edge, Side::Second));
    }

    /// Queues the endpoint that `node` is of each of its live edges.
    fn push_edges_of<C: Cost, Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, node: NodeId) {
        for entry in graph.adjacent(node) {
            self.endpoints.push(endpoint_index(entry.edge, entry.side));
        }
    }

    /// Removes the options of `node` with an ∞ unary cost.
    fn remove_infinite<C: Cost, Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        node: NodeId,
    ) -> Result<(), Wipeout> {
        let options = graph.domain(node).count();
        remove_infinite_unary(graph, node)?;
        if graph.domain(node).count() < options {
            self.push_edges_of(graph, node);
        }
        Ok(())
    }

    /// Removes the live options of the endpoint `O` of `edge` that have no
    /// live option of the other endpoint at finite cost, in ascending order.
    ///
    /// It removes what testing each live option's ∞ row or column against
    /// the other endpoint's domain would, in the same order, but skips work
    /// that cannot remove anything:
    ///
    /// - **Count bound.** An option with k ∞ entries keeps a finite partner
    ///   whenever the other endpoint has more than k live options. When the
    ///   most ∞ entries of any option of this endpoint, counted over every
    ///   row and column at interning
    ///   ([`most_infinities`](crate::working::OrientedMatrix::most_infinities)),
    ///   is below the other endpoint's live count, nothing can go and there is
    ///   no scan. A matrix without ∞ is the case k = 0, skipped whenever the
    ///   other endpoint has a live option. LLVM's `worst_row` and
    ///   `worst_col` cannot serve, because they leave out row and column 0.
    /// - **Intersection over the other endpoint.** Otherwise the options to
    ///   remove are this endpoint's domain intersected with the ∞ set
    ///   ([`own_infinities`](crate::working::OrientedMatrix::own_infinities))
    ///   of each live option of the other endpoint, the interned row and
    ///   column ∞ masks. The intersection stops once it is empty, which
    ///   usually takes one or two options, and lives in a reused scratch set.
    ///   It is the same set as the plain test gives, because removing options
    ///   of this endpoint leaves the other endpoint's domain as it is.
    fn revise<C: Cost, Obs: Observer<C>, O: Orientation>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        edge: GraphEdge,
    ) -> Result<(), Wipeout> {
        let node = graph.endpoint(edge, O::SIDE);
        let partner = graph.endpoint(edge, O::SIDE.other());
        let matrix = graph.matrix::<O>(edge);
        let mut removed = false;
        if matrix.most_infinities() >= graph.domain(partner).count() {
            let unsupported = &mut self.unsupported;
            unsupported.clone_from(graph.domain(node));
            for other in graph.domain(partner).iter() {
                if unsupported.count() == 0 {
                    break;
                }
                unsupported.intersect_with(matrix.own_infinities(other));
            }
            for own in unsupported.iter() {
                graph.remove_option(node, own, Reason::InfiniteSupport { edge });
                removed = true;
            }
        }
        if graph.domain(node).count() == 0 {
            return Err(Wipeout { node });
        }
        if removed {
            self.push_edges_of(graph, node);
        }
        Ok(())
    }

    /// Drops all queued work.
    pub(super) fn clear(&mut self) {
        self.nodes.clear();
        self.endpoints.clear();
    }
}

impl<C: Cost> PropagatorClass<C> for HardPropagation {
    fn notify<Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, change: GraphChange) {
        match change {
            // The node is queued too, so that a removal which empties its
            // domain is found even when it has no live edges.
            GraphChange::OptionRemoved { node, .. } => {
                if !graph.is_eliminated(node) {
                    self.nodes.push(node.index());
                }
                self.push_edges_of(graph, node);
            }
            GraphChange::EdgeCreated { edge } => self.push_edge(edge),
            // Cost moves leave the ∞ entries as they are.
            GraphChange::EdgeDisconnected { .. }
            | GraphChange::EdgeProjected { .. }
            | GraphChange::EdgeExtended { .. } => {}
        }
    }

    /// Removes the ∞ unary options of the next queued node, or else revises
    /// the far endpoint of the next queued endpoint's edge, if it is live.
    fn step<Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        _top: C,
        blamed: &mut Option<GraphEdge>,
    ) -> Result<bool, Wipeout> {
        if let Some(index) = self.nodes.pop() {
            self.remove_infinite(graph, NodeId::new(index))?;
        } else if let Some(index) = self.endpoints.pop() {
            let (edge, changed) = endpoint_at(index);
            if graph.is_live(edge) {
                *blamed = Some(edge);
                match changed.other() {
                    Side::First => self.revise::<_, _, AtFirst>(graph, edge)?,
                    Side::Second => self.revise::<_, _, AtSecond>(graph, edge)?,
                }
            }
        } else {
            return Ok(false);
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Instance;

    const INF: i64 = i64::MAX;

    /// Revises the endpoint `O` of the only edge of two nodes joined by the
    /// `rows`×`cols` matrix `costs`, after the other endpoint keeps only
    /// `partner_domain`. Returns the domain it leaves, and the one the plain
    /// revision gives: the live options with a live partner at finite cost.
    fn revised<O: Orientation>(
        rows: usize,
        cols: usize,
        costs: Vec<i64>,
        partner_domain: &[usize],
    ) -> (Vec<usize>, Vec<usize>) {
        let mut builder = Instance::builder();
        let first = builder.add_node(vec![0; rows]).unwrap();
        let second = builder.add_node(vec![0; cols]).unwrap();
        let matrix = builder.add_matrix(rows, cols, costs).unwrap();
        builder.add_edge(first, second, matrix).unwrap();
        let instance = builder.build().unwrap();
        let mut graph = WorkingGraph::new(&instance);
        let edge = GraphEdge::new(0);
        let node = graph.endpoint(edge, O::SIDE);
        let partner = graph.endpoint(edge, O::SIDE.other());
        for option in 0..graph.domain(partner).len() {
            if !partner_domain.contains(&option) {
                graph.remove_option(partner, option, Reason::ANY_DECISION);
            }
        }
        let matrix = graph.matrix::<O>(edge);
        let plain = (0..graph.domain(node).len())
            .filter(|&own| {
                graph
                    .domain(partner)
                    .iter()
                    .any(|other| !matrix.cost(own, other).is_infinite())
            })
            .collect();

        let mut class = HardPropagation::new(&graph);
        let result = class.revise::<_, _, O>(&mut graph, edge);

        let left: Vec<usize> = graph.domain(node).iter().collect();
        assert_eq!(result.is_err(), left.is_empty());
        (left, plain)
    }

    /// Checks the revision from both endpoints against the plain one, for
    /// every listed domain of the other endpoint.
    fn check(rows: usize, cols: usize, costs: &[i64], partner_domains: &[&[usize]]) {
        for partner_domain in partner_domains {
            let (left, plain) = revised::<AtFirst>(rows, cols, costs.to_vec(), partner_domain);
            assert_eq!(left, plain, "first endpoint, partner domain {partner_domain:?}");
            let (left, plain) = revised::<AtSecond>(rows, cols, costs.to_vec(), partner_domain);
            assert_eq!(left, plain, "second endpoint, partner domain {partner_domain:?}");
        }
    }

    const DOMAINS_OF_TWO: [&[usize]; 3] = [&[0, 1], &[0], &[1]];

    #[test]
    fn a_matrix_without_infinities_removes_nothing() {
        check(2, 2, &[1, 2, 3, 4], &DOMAINS_OF_TWO);
    }

    #[test]
    fn an_infinite_diagonal_removes_the_option_of_a_single_partner() {
        check(2, 2, &[INF, 0, 0, INF], &DOMAINS_OF_TWO);
        assert_eq!(revised::<AtFirst>(2, 2, vec![INF, 0, 0, INF], &[1]).0, [0]);
    }

    /// Row and column 0 are the ones LLVM's `worst_row` and `worst_col`
    /// leave out, and row 0 has no finite entry. The matrix is its own
    /// transpose, so revising both endpoints covers the transpose too.
    #[test]
    fn infinities_in_option_0_remove_what_the_plain_revision_removes() {
        let costs = [INF, INF, INF, 0];
        check(2, 2, &costs, &DOMAINS_OF_TWO);
        assert_eq!(revised::<AtFirst>(2, 2, costs.to_vec(), &[0, 1]).0, [1]);
        assert_eq!(revised::<AtSecond>(2, 2, costs.to_vec(), &[0]).0, Vec::<usize>::new());
    }

    /// Row 0 has more ∞ entries than the second endpoint has live options,
    /// but a finite one among them is still live.
    #[test]
    fn a_row_with_more_infinities_than_live_partners_keeps_a_finite_one() {
        let costs = [INF, INF, 0, INF, 0, 0];
        check(2, 3, &costs, &[&[0, 1, 2], &[2], &[0, 1], &[1], &[0]]);
        let transposed = [INF, INF, INF, 0, 0, 0];
        check(3, 2, &transposed, &DOMAINS_OF_TWO);
        assert_eq!(revised::<AtFirst>(2, 3, costs.to_vec(), &[2]).0, [0, 1]);
    }
}
