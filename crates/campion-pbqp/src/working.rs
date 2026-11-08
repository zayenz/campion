//! The solver's working graph: a trailed overlay on an immutable [`Instance`].
//!
//! [`WorkingGraph`] borrows the instance and reads its tables without copying
//! them. At setup it merges parallel edges into one edge with the summed
//! matrix, the only tables it creates. On top of that it keeps what search
//! changes: live options as one bitset per node, and adjacency lists from
//! which an edge can be disconnected in O(1). Every change goes on a trail, so
//! [`WorkingGraph::undo_to`] returns the graph exactly to a [`Mark`].
//!
//! Edge matrices are read through an [`Orientation`], a zero-sized type that
//! lets one kernel serve both endpoints of the stored matrix. Callers dispatch
//! once on an adjacency entry's [`Side`]:
//!
//! ```ignore
//! match entry.side {
//!     Side::First => kernel::<AtFirst>(graph, entry),
//!     Side::Second => kernel::<AtSecond>(graph, entry),
//! }
//! ```

use std::collections::BTreeMap;
use std::iter::zip;
use std::marker::PhantomData;
use std::sync::Arc;

use campion_core::Cost;

use crate::bitset::Bitset;
use crate::metadata::MatrixMetadata;
use crate::model::{EdgeId, Instance, Matrix, MatrixId, NodeId};

// Parallel workers each own a working graph (D12).
const _: () = {
    const fn assert_send<T: Send>() {}
    assert_send::<WorkingGraph<'static, i64>>();
    assert_send::<WorkingGraph<'static, f64>>();
};

/// Identifies an edge of the working graph, which can stand for several edges
/// of the instance.
///
/// Edges are numbered by the first appearance of their node pair among the
/// instance's edges, so without parallel edges an edge has the index of its
/// instance edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct GraphEdge(usize);

impl GraphEdge {
    pub(crate) fn index(self) -> usize {
        self.0
    }
}

/// The endpoint of an edge that a node is. Rows of an edge's matrix are the
/// options of its first endpoint, which has the lower id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    First,
    Second,
}

impl Side {
    fn index(self) -> usize {
        match self {
            Side::First => 0,
            Side::Second => 1,
        }
    }
}

/// The endpoint an edge matrix is read from, chosen at compile time.
pub(crate) trait Orientation {
    const SIDE: Side;
}

/// Reads an edge matrix from its first endpoint: rows are own options.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AtFirst;

/// Reads an edge matrix from its second endpoint: columns are own options.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AtSecond;

impl Orientation for AtFirst {
    const SIDE: Side = Side::First;
}

impl Orientation for AtSecond {
    const SIDE: Side = Side::Second;
}

/// An edge matrix seen from one endpoint, with that endpoint's options first.
#[derive(Debug)]
pub(crate) struct OrientedMatrix<'g, C, O> {
    matrix: &'g Matrix<C>,
    metadata: &'g MatrixMetadata,
    orientation: PhantomData<O>,
}

impl<C: Cost, O: Orientation> OrientedMatrix<'_, C, O> {
    /// Returns the cost of choosing `own` at this endpoint and `other` at the
    /// other one.
    pub(crate) fn cost(&self, own: usize, other: usize) -> C {
        match O::SIDE {
            Side::First => self.matrix.cost(own, other),
            Side::Second => self.matrix.cost(other, own),
        }
    }

    /// Returns the options of the other endpoint whose cost with `own` is ∞.
    pub(crate) fn infinities(&self, own: usize) -> &Bitset {
        match O::SIDE {
            Side::First => &self.metadata.row_infinities[own],
            Side::Second => &self.metadata.col_infinities[own],
        }
    }
}

/// An entry of a node's adjacency list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Adjacent {
    pub(crate) neighbour: NodeId,
    pub(crate) edge: GraphEdge,
    /// The side of the node whose list holds this entry.
    pub(crate) side: Side,
}

/// A point on the trail that [`WorkingGraph::undo_to`] can return to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Mark(usize);

/// The solver's working graph over an instance.
///
/// Nodes are the instance's nodes and options keep their original indices.
/// Only [`remove_option`](Self::remove_option) and
/// [`disconnect`](Self::disconnect) change the graph, and both record the
/// change on the trail. `Clone` copies the changeable state and shares the
/// instance and the merged tables.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WorkingGraph<'a, C> {
    instance: &'a Instance<C>,
    merged: Arc<MergedEdges<C>>,
    /// The live options of each node.
    domains: Vec<Bitset>,
    /// The live edges at each node.
    adjacency: Vec<Vec<Adjacent>>,
    /// For each live edge, the position of its entry in the list of its first
    /// and of its second endpoint; `None` once disconnected.
    slots: Vec<Option<[usize; 2]>>,
    trail: Vec<Change>,
}

impl<'a, C: Cost> WorkingGraph<'a, C> {
    /// Builds the working graph of `instance`, with every option live and
    /// every edge connected.
    pub(crate) fn new(instance: &'a Instance<C>) -> Self {
        let merged = merge_parallel_edges(instance);
        let domains = (0..instance.node_count())
            .map(|index| full_domain(instance.domain_size(NodeId(index))))
            .collect();
        let mut adjacency = vec![Vec::new(); instance.node_count()];
        let slots = merged
            .edges
            .iter()
            .enumerate()
            .map(|(index, edge)| {
                let positions = edge.entries(GraphEdge(index)).map(|(node, entry)| {
                    let list: &mut Vec<Adjacent> = &mut adjacency[node.0];
                    list.push(entry);
                    list.len() - 1
                });
                Some(positions)
            })
            .collect();
        Self {
            instance,
            merged: Arc::new(merged),
            domains,
            adjacency,
            slots,
            trail: Vec::new(),
        }
    }

    pub(crate) fn instance(&self) -> &'a Instance<C> {
        self.instance
    }

    pub(crate) fn node_count(&self) -> usize {
        self.domains.len()
    }

    /// Returns the number of edges, connected or not.
    pub(crate) fn edge_count(&self) -> usize {
        self.merged.edges.len()
    }

    /// Returns the first and the second endpoint of `edge`.
    pub(crate) fn endpoints(&self, edge: GraphEdge) -> (NodeId, NodeId) {
        let edge = &self.merged.edges[edge.0];
        (edge.first, edge.second)
    }

    /// Returns the instance edges that `edge` stands for, in id order. They
    /// all have the endpoints of `edge`.
    pub(crate) fn sources(&self, edge: GraphEdge) -> &[EdgeId] {
        &self.merged.edges[edge.0].sources
    }

    pub(crate) fn is_live(&self, edge: GraphEdge) -> bool {
        self.slots[edge.0].is_some()
    }

    /// Returns the live edges at `node`, in no particular order.
    pub(crate) fn adjacent(&self, node: NodeId) -> &[Adjacent] {
        &self.adjacency[node.0]
    }

    /// Returns the number of live edges at `node`.
    pub(crate) fn degree(&self, node: NodeId) -> usize {
        self.adjacency[node.0].len()
    }

    /// Returns the live options of `node`.
    pub(crate) fn domain(&self, node: NodeId) -> &Bitset {
        &self.domains[node.0]
    }

    /// Returns the normalised matrix of `edge`, read from the endpoint that
    /// `O` names.
    pub(crate) fn matrix<O: Orientation>(&self, edge: GraphEdge) -> OrientedMatrix<'_, C, O> {
        let (matrix, metadata) = match self.merged.edges[edge.0].matrix {
            MatrixRef::Instance(id) => (self.instance.matrix(id), self.instance.metadata(id)),
            MatrixRef::Merged(index) => {
                let sum = &self.merged.sums[index];
                (&sum.matrix, &sum.metadata)
            }
        };
        OrientedMatrix {
            matrix,
            metadata,
            orientation: PhantomData,
        }
    }

    /// Removes `option` from the live options of `node`, and returns whether
    /// it was live. The domain may become empty.
    ///
    /// # Panics
    ///
    /// Panics if `node` has no such option.
    pub(crate) fn remove_option(&mut self, node: NodeId, option: usize) -> bool {
        let domain = &mut self.domains[node.0];
        if !domain.contains(option) {
            return false;
        }
        domain.remove(option);
        self.trail.push(Change::OptionRemoved { node, option });
        true
    }

    /// Removes `edge` from the adjacency lists of its endpoints in O(1).
    ///
    /// # Panics
    ///
    /// Panics if `edge` is already disconnected.
    pub(crate) fn disconnect(&mut self, edge: GraphEdge) {
        let positions = self.slots[edge.0].take().expect("edge already disconnected");
        let (first, second) = self.endpoints(edge);
        self.remove_entry(first, positions[Side::First.index()]);
        self.remove_entry(second, positions[Side::Second.index()]);
        self.trail.push(Change::EdgeDisconnected { edge, positions });
    }

    /// Returns the current point on the trail.
    pub(crate) fn mark(&self) -> Mark {
        Mark(self.trail.len())
    }

    /// Undoes every change made since `mark`, latest first, which restores
    /// the graph exactly, including the order of its adjacency lists.
    ///
    /// # Panics
    ///
    /// Panics if `mark` is later than the current point, because the changes
    /// after it were already undone.
    pub(crate) fn undo_to(&mut self, mark: Mark) {
        assert!(mark.0 <= self.trail.len(), "mark is later than the trail");
        while self.trail.len() > mark.0 {
            match self.trail.pop().expect("the trail is longer than the mark") {
                Change::OptionRemoved { node, option } => self.domains[node.0].insert(option),
                Change::EdgeDisconnected { edge, positions } => self.reconnect(edge, positions),
            }
        }
    }

    /// Swap-removes the entry at `position` from the list of `node`, and
    /// points the slot of the entry moved into its place at that position.
    fn remove_entry(&mut self, node: NodeId, position: usize) {
        let list = &mut self.adjacency[node.0];
        list.swap_remove(position);
        if let Some(&moved) = list.get(position) {
            self.set_slot(moved, position);
        }
    }

    /// Reverses [`disconnect`](Self::disconnect): puts each entry of `edge`
    /// back at its position and returns the entry that took its place to the
    /// end of the list.
    fn reconnect(&mut self, edge: GraphEdge, positions: [usize; 2]) {
        for (node, entry) in self.merged.edges[edge.0].entries(edge) {
            let position = positions[entry.side.index()];
            let list = &mut self.adjacency[node.0];
            list.push(entry);
            let last = list.len() - 1;
            if position != last {
                list.swap(position, last);
                let moved = list[last];
                self.set_slot(moved, last);
            }
        }
        self.slots[edge.0] = Some(positions);
    }

    /// Records that `entry` sits at `position` in its node's list.
    fn set_slot(&mut self, entry: Adjacent, position: usize) {
        let positions = self.slots[entry.edge.0]
            .as_mut()
            .expect("adjacency lists hold only live edges");
        positions[entry.side.index()] = position;
    }
}

/// A reversible change, recorded on the trail.
#[derive(Debug, Clone, PartialEq)]
enum Change {
    OptionRemoved {
        node: NodeId,
        option: usize,
    },
    /// The edge's entries were at these positions in the lists of its first
    /// and second endpoint.
    EdgeDisconnected {
        edge: GraphEdge,
        positions: [usize; 2],
    },
}

/// The edges of the working graph and the matrices that merging created.
/// Built once at setup and shared by every clone.
#[derive(Debug, PartialEq)]
struct MergedEdges<C> {
    /// Indexed by [`GraphEdge`].
    edges: Vec<MergedEdge>,
    /// The summed matrices of edges with more than one source.
    sums: Vec<OwnedMatrix<C>>,
}

#[derive(Debug, PartialEq)]
struct MergedEdge {
    first: NodeId,
    second: NodeId,
    matrix: MatrixRef,
    /// The instance edges summed into this edge, in id order.
    sources: Vec<EdgeId>,
}

impl MergedEdge {
    /// Returns each endpoint with its adjacency entry for this edge, the
    /// first endpoint first.
    fn entries(&self, id: GraphEdge) -> [(NodeId, Adjacent); 2] {
        let at = |node, neighbour, side| {
            (
                node,
                Adjacent {
                    neighbour,
                    edge: id,
                    side,
                },
            )
        };
        [
            at(self.first, self.second, Side::First),
            at(self.second, self.first, Side::Second),
        ]
    }
}

/// Where an edge's normalised matrix lives.
#[derive(Debug, Clone, Copy, PartialEq)]
enum MatrixRef {
    /// The instance's matrix of the edge's only source.
    Instance(MatrixId),
    /// An index into [`MergedEdges::sums`].
    Merged(usize),
}

#[derive(Debug, PartialEq)]
struct OwnedMatrix<C> {
    matrix: Matrix<C>,
    metadata: MatrixMetadata,
}

/// Groups the instance's edges by node pair, and sums the normalised matrices
/// of each group with more than one edge.
fn merge_parallel_edges<C: Cost>(instance: &Instance<C>) -> MergedEdges<C> {
    let mut sums = Vec::new();
    let edges = group_parallel_edges(instance)
        .into_iter()
        .map(|sources| {
            let edge = instance.edge(sources[0]);
            let matrix = if let [only] = sources[..] {
                MatrixRef::Instance(instance.edge(only).matrix)
            } else {
                let matrix = sum_of_matrices(instance, &sources);
                let metadata = MatrixMetadata::of(&matrix);
                sums.push(OwnedMatrix { matrix, metadata });
                MatrixRef::Merged(sums.len() - 1)
            };
            MergedEdge {
                first: edge.first,
                second: edge.second,
                matrix,
                sources,
            }
        })
        .collect();
    MergedEdges { edges, sums }
}

/// Returns the edges of each node pair, ordered by the pair's first edge.
fn group_parallel_edges<C: Cost>(instance: &Instance<C>) -> Vec<Vec<EdgeId>> {
    let mut groups: Vec<Vec<EdgeId>> = Vec::new();
    // A BTreeMap keeps solver setup free of hash order (D18).
    let mut group_of_pair = BTreeMap::new();
    for (index, edge) in instance.edges().iter().enumerate() {
        let group = *group_of_pair.entry((edge.first, edge.second)).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[group].push(EdgeId(index));
    }
    groups
}

/// Adds the normalised matrices of `sources`, which share their endpoints.
///
/// The builder bounds every sum of finite costs, so only an ∞ entry makes an
/// entry of the sum ∞.
fn sum_of_matrices<C: Cost>(instance: &Instance<C>, sources: &[EdgeId]) -> Matrix<C> {
    let mut matrices = sources.iter().map(|&id| instance.matrix(instance.edge(id).matrix));
    let first = matrices.next().expect("a merged edge has sources");
    let mut costs = first.costs().to_vec();
    for matrix in matrices {
        for (sum, &cost) in zip(&mut costs, matrix.costs()) {
            *sum = sum.plus(cost);
        }
    }
    Matrix::new(first.rows(), first.cols(), costs)
}

fn full_domain(size: usize) -> Bitset {
    let mut domain = Bitset::new(size);
    for option in 0..size {
        domain.insert(option);
    }
    domain
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use campion_testkit::property_config;
    use proptest::prelude::*;
    use proptest::sample::Index;

    use super::*;
    use crate::model::Assignment;

    const INF: i64 = i64::MAX;
    const MAX_OPTIONS: usize = 4;

    /// An edge to add: two node indices, possibly equal or in either order,
    /// and enough costs for the largest matrix.
    type EdgeSpec = (usize, usize, Vec<i64>);

    fn cost() -> impl Strategy<Value = i64> {
        prop_oneof![9 => -5..=5_i64, 1 => Just(INF)]
    }

    /// Instances with parallel edges given in both endpoint orders.
    fn instances() -> impl Strategy<Value = Instance<i64>> {
        (1..=5_usize)
            .prop_flat_map(|nodes| {
                let edge = (
                    0..nodes,
                    0..nodes,
                    prop::collection::vec(cost(), MAX_OPTIONS * MAX_OPTIONS),
                );
                (
                    prop::collection::vec(1..=MAX_OPTIONS, nodes),
                    prop::collection::vec(edge, 0..=8),
                )
            })
            .prop_map(|(domain_sizes, edges)| build(&domain_sizes, &edges))
    }

    /// Builds an instance with free options, skipping edges from a node to
    /// itself.
    fn build(domain_sizes: &[usize], edges: &[EdgeSpec]) -> Instance<i64> {
        let mut builder = Instance::builder();
        let nodes: Vec<NodeId> = domain_sizes
            .iter()
            .map(|&size| builder.add_node(vec![0; size]).unwrap())
            .collect();
        for (from, to, costs) in edges.iter().filter(|(from, to, _)| from != to) {
            let (rows, cols) = (domain_sizes[*from], domain_sizes[*to]);
            let matrix = builder.add_matrix(rows, cols, costs[..rows * cols].to_vec()).unwrap();
            builder.add_edge(nodes[*from], nodes[*to], matrix).unwrap();
        }
        builder.build().unwrap()
    }

    fn graph_edges(graph: &WorkingGraph<'_, i64>) -> impl Iterator<Item = GraphEdge> {
        (0..graph.edge_count()).map(GraphEdge)
    }

    fn assignments(instance: &Instance<i64>) -> Vec<Assignment> {
        let mut assignments = vec![vec![]];
        for index in 0..instance.node_count() {
            let options = 0..instance.domain_size(NodeId::new(index));
            assignments = assignments
                .iter()
                .flat_map(|prefix: &Assignment| options.clone().map(|option| [prefix.as_slice(), &[option]].concat()))
                .collect();
        }
        assignments
    }

    /// The sum over the instance's normalised edge matrices.
    fn instance_edge_cost(instance: &Instance<i64>, assignment: &[usize]) -> i64 {
        instance.edges().iter().fold(0, |sum, edge| {
            let cost = instance
                .matrix(edge.matrix())
                .cost(assignment[edge.first().index()], assignment[edge.second().index()]);
            sum.plus(cost)
        })
    }

    fn graph_edge_cost(graph: &WorkingGraph<'_, i64>, assignment: &[usize]) -> i64 {
        graph_edges(graph).fold(0, |sum, edge| {
            let (first, second) = graph.endpoints(edge);
            let cost = graph
                .matrix::<AtFirst>(edge)
                .cost(assignment[first.index()], assignment[second.index()]);
            sum.plus(cost)
        })
    }

    /// Checks the adjacency lists and oriented matrices against a
    /// recomputation from the live edges and the instance.
    fn assert_adjacency_matches(graph: &WorkingGraph<'_, i64>) {
        let mut expected = vec![Vec::new(); graph.node_count()];
        for edge in graph_edges(graph).filter(|&edge| graph.is_live(edge)) {
            let (first, second) = graph.endpoints(edge);
            expected[first.index()].push(Adjacent {
                neighbour: second,
                edge,
                side: Side::First,
            });
            expected[second.index()].push(Adjacent {
                neighbour: first,
                edge,
                side: Side::Second,
            });
        }
        for (index, expected) in expected.iter().enumerate() {
            let node = NodeId::new(index);
            let mut actual = graph.adjacent(node).to_vec();
            actual.sort_by_key(|entry| entry.edge);
            assert_eq!(&actual, expected, "adjacency of {node:?}");
            assert_eq!(graph.degree(node), expected.len());
            for &entry in expected {
                match entry.side {
                    Side::First => assert_oriented_matrix::<AtFirst>(graph, node, entry),
                    Side::Second => assert_oriented_matrix::<AtSecond>(graph, node, entry),
                }
            }
        }
    }

    /// Checks every entry of the matrix of `entry` read from `node` against
    /// the sum of its sources, oriented by which endpoint `node` is.
    fn assert_oriented_matrix<O: Orientation>(graph: &WorkingGraph<'_, i64>, node: NodeId, entry: Adjacent) {
        let instance = graph.instance();
        let matrix = graph.matrix::<O>(entry.edge);
        for own in 0..instance.domain_size(node) {
            for other in 0..instance.domain_size(entry.neighbour) {
                let expected = graph.sources(entry.edge).iter().fold(0, |sum, &source| {
                    let edge = instance.edge(source);
                    let table = instance.matrix(edge.matrix());
                    let cost = if edge.first() == node {
                        table.cost(own, other)
                    } else {
                        table.cost(other, own)
                    };
                    sum.plus(cost)
                });
                assert_eq!(matrix.cost(own, other), expected);
                assert_eq!(matrix.infinities(own).contains(other), expected.is_infinite());
            }
        }
    }

    #[derive(Debug, Clone)]
    enum Step {
        RemoveOption {
            node: usize,
            option: usize,
        },
        /// Disconnects the live edge at this index among the live edges.
        Disconnect(Index),
        Mark,
        Undo,
    }

    fn steps() -> impl Strategy<Value = Vec<Step>> {
        let step = prop_oneof![
            3 => (0..5_usize, 0..MAX_OPTIONS).prop_map(|(node, option)| Step::RemoveOption { node, option }),
            3 => any::<Index>().prop_map(Step::Disconnect),
            2 => Just(Step::Mark),
            2 => Just(Step::Undo),
        ];
        prop::collection::vec(step, 0..40)
    }

    proptest! {
        #![proptest_config(property_config())]

        #[test]
        fn merging_keeps_every_assignment_cost(instance in instances()) {
            let graph = WorkingGraph::new(&instance);

            for assignment in assignments(&instance) {
                prop_assert_eq!(graph_edge_cost(&graph, &assignment), instance_edge_cost(&instance, &assignment));
            }
            let mut sources: Vec<EdgeId> = graph_edges(&graph).flat_map(|edge| graph.sources(edge).to_vec()).collect();
            sources.sort();
            prop_assert_eq!(sources, (0..instance.edge_count()).map(EdgeId).collect::<Vec<_>>());
            for edge in graph_edges(&graph) {
                for &source in graph.sources(edge) {
                    let source = instance.edge(source);
                    prop_assert_eq!((source.first(), source.second()), graph.endpoints(edge));
                }
            }
            let pairs: BTreeSet<_> = graph_edges(&graph).map(|edge| graph.endpoints(edge)).collect();
            prop_assert_eq!(pairs.len(), graph.edge_count());
            for index in 0..instance.node_count() {
                let node = NodeId::new(index);
                prop_assert_eq!(graph.domain(node).count(), instance.domain_size(node));
            }
            assert_adjacency_matches(&graph);
        }

        #[test]
        fn undo_returns_to_the_graph_at_the_mark(instance in instances(), steps in steps()) {
            let mut graph = WorkingGraph::new(&instance);
            let start = graph.mark();
            let mut marks = Vec::new();
            for step in steps {
                match step {
                    Step::RemoveOption { node, option } => {
                        let node = NodeId::new(node % instance.node_count());
                        let option = option % instance.domain_size(node);
                        let was_live = graph.domain(node).contains(option);
                        prop_assert_eq!(graph.remove_option(node, option), was_live);
                        prop_assert!(!graph.domain(node).contains(option));
                    }
                    Step::Disconnect(index) => {
                        let live: Vec<GraphEdge> = graph_edges(&graph).filter(|&edge| graph.is_live(edge)).collect();
                        if !live.is_empty() {
                            let edge = *index.get(&live);
                            graph.disconnect(edge);
                            prop_assert!(!graph.is_live(edge));
                        }
                    }
                    Step::Mark => marks.push((graph.mark(), graph.clone())),
                    Step::Undo => {
                        if let Some((mark, snapshot)) = marks.pop() {
                            graph.undo_to(mark);
                            prop_assert_eq!(&graph, &snapshot);
                        }
                    }
                }
                assert_adjacency_matches(&graph);
            }
            while let Some((mark, snapshot)) = marks.pop() {
                graph.undo_to(mark);
                prop_assert_eq!(&graph, &snapshot);
            }
            graph.undo_to(start);
            prop_assert_eq!(graph, WorkingGraph::new(&instance));
        }
    }

    #[test]
    fn parallel_edges_in_either_order_merge_into_one_sum() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![0, 0]).unwrap();
        let b = builder.add_node(vec![0, 0, 0]).unwrap();
        let ab = builder.add_matrix(2, 3, vec![0, 1, 2, 3, INF, 5]).unwrap();
        let ba = builder.add_matrix(3, 2, vec![10, 40, 20, 50, 30, INF]).unwrap();
        let e0 = builder.add_edge(a, b, ab).unwrap();
        let e1 = builder.add_edge(b, a, ba).unwrap();
        let instance = builder.build().unwrap();

        let graph = WorkingGraph::new(&instance);

        assert_eq!(graph.edge_count(), 1);
        let edge = GraphEdge(0);
        assert_eq!(graph.endpoints(edge), (a, b));
        assert_eq!(graph.sources(edge), [e0, e1]);
        let matrix = graph.matrix::<AtFirst>(edge);
        let sum = [[10, 21, 32], [43, INF, INF]];
        for (row, costs) in sum.iter().enumerate() {
            for (col, &cost) in costs.iter().enumerate() {
                assert_eq!(matrix.cost(row, col), cost);
            }
        }
    }

    #[test]
    fn a_single_edge_reads_the_instance_matrix() {
        let instance = build(&[2, 2], &[(1, 0, vec![0, 1, 2, 3])]);

        let graph = WorkingGraph::new(&instance);

        let matrix = graph.matrix::<AtSecond>(GraphEdge(0));
        assert!(std::ptr::eq(
            matrix.matrix,
            instance.matrix(instance.edges()[0].matrix())
        ));
    }

    #[test]
    #[should_panic(expected = "edge already disconnected")]
    fn disconnecting_twice_panics() {
        let instance = build(&[2, 2], &[(0, 1, vec![0; 4])]);
        let mut graph = WorkingGraph::new(&instance);

        graph.disconnect(GraphEdge(0));
        graph.disconnect(GraphEdge(0));
    }

    #[test]
    #[should_panic(expected = "mark is later than the trail")]
    fn undoing_to_an_undone_mark_panics() {
        let instance = build(&[2], &[]);
        let mut graph = WorkingGraph::new(&instance);
        let start = graph.mark();
        graph.remove_option(NodeId::new(0), 1);
        let later = graph.mark();

        graph.undo_to(start);
        graph.undo_to(later);
    }
}
