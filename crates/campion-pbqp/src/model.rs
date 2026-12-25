use std::iter::zip;

use campion_core::Cost;

use crate::metadata::MatrixMetadata;

/// Identifies a node. Node ids count up from zero in the order the builder
/// added the nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub(crate) usize);

impl NodeId {
    /// Creates the id of the node at `index`, whether or not that node exists.
    pub fn new(index: usize) -> Self {
        Self(index)
    }

    /// Returns the position of the node in [`Instance::nodes`].
    pub fn index(self) -> usize {
        self.0
    }
}

/// Identifies an edge. Edge ids count up from zero in the order the builder
/// added the edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EdgeId(pub(crate) usize);

impl EdgeId {
    /// Returns the position of the edge in [`Instance::edges`].
    pub fn index(self) -> usize {
        self.0
    }
}

/// Identifies a stored cost vector. Equal vectors have equal ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VectorId(pub(crate) usize);

/// Identifies a stored matrix. Equal matrices have equal ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MatrixId(pub(crate) usize);

/// The chosen option of every node, ordered by node id.
pub type Assignment = Vec<usize>;

/// A dense matrix of costs in row-major order.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Matrix<C> {
    rows: usize,
    cols: usize,
    costs: Vec<C>,
}

impl<C: Clone> Matrix<C> {
    /// Creates a matrix. `costs` must hold `rows * cols` entries.
    pub(crate) fn new(rows: usize, cols: usize, costs: Vec<C>) -> Self {
        Self { rows, cols, costs }
    }

    /// Returns the number of rows.
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// Returns the number of columns.
    pub fn cols(&self) -> usize {
        self.cols
    }

    /// Returns the cost at `row` and `col`.
    ///
    /// # Panics
    ///
    /// Panics if `row` or `col` is outside the matrix.
    #[inline]
    pub fn cost(&self, row: usize, col: usize) -> C {
        assert!(row < self.rows && col < self.cols, "matrix position out of range");
        self.costs[row * self.cols + col].clone()
    }

    /// Returns all costs in row-major order.
    pub fn costs(&self) -> &[C] {
        &self.costs
    }

    /// Returns this matrix with rows and columns swapped.
    pub(crate) fn transposed(&self) -> Self {
        let costs = (0..self.cols)
            .flat_map(|col| (0..self.rows).map(move |row| self.cost(row, col)))
            .collect();
        Self::new(self.cols, self.rows, costs)
    }
}

/// A variable of the instance, which takes one option from its cost vector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub(crate) original_costs: VectorId,
    pub(crate) costs: VectorId,
    pub(crate) label: Option<String>,
    pub(crate) option_labels: Option<Vec<String>>,
    pub(crate) edges: Vec<EdgeId>,
}

impl Node {
    /// Returns the cost vector exactly as the caller gave it.
    pub fn original_costs(&self) -> VectorId {
        self.original_costs
    }

    /// Returns the normalised cost vector.
    pub fn costs(&self) -> VectorId {
        self.costs
    }

    /// Returns the node's label, if it has one.
    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    /// Returns one label per option, if the node has them.
    pub fn option_labels(&self) -> Option<&[String]> {
        self.option_labels.as_deref()
    }

    /// Returns the edges at this node, in the order they were added.
    pub fn edges(&self) -> &[EdgeId] {
        &self.edges
    }
}

/// A cost matrix between two different nodes.
///
/// The endpoints are stored with `first < second`. Rows of the matrices are
/// options of `first` and columns are options of `second`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edge {
    pub(crate) first: NodeId,
    pub(crate) second: NodeId,
    pub(crate) original_matrix: MatrixId,
    pub(crate) matrix: MatrixId,
}

impl Edge {
    /// Returns the endpoint with the lower id.
    pub fn first(&self) -> NodeId {
        self.first
    }

    /// Returns the endpoint with the higher id.
    pub fn second(&self) -> NodeId {
        self.second
    }

    /// Returns the matrix with the caller's costs. If the caller gave the
    /// endpoints in the opposite order, this is the transpose of their matrix.
    pub fn original_matrix(&self) -> MatrixId {
        self.original_matrix
    }

    /// Returns the normalised matrix.
    pub fn matrix(&self) -> MatrixId {
        self.matrix
    }
}

/// A checked PBQP instance, built with [`Instance::builder`].
///
/// Each node and edge refers to two cost tables. The original tables hold the
/// caller's costs and never change, so a checker can read them. A normalised
/// table is the original table, shifted up until its lowest cost is zero if
/// that cost is negative. Forbidden choices are the same in both, and
/// [`offset`](Instance::offset) relates their sums.
#[derive(Debug, Clone, PartialEq)]
pub struct Instance<C> {
    pub(crate) nodes: Vec<Node>,
    pub(crate) edges: Vec<Edge>,
    pub(crate) vectors: Vec<Vec<C>>,
    pub(crate) matrices: Vec<Matrix<C>>,
    /// The metadata of each matrix, at the matrix's index.
    pub(crate) metadata: Vec<MatrixMetadata>,
    pub(crate) offset: C,
    pub(crate) digits: u32,
}

impl<C: Cost> Instance<C> {
    /// Returns the number of nodes.
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Returns the number of edges.
    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    /// Returns all nodes, ordered by id.
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// Returns all edges, ordered by id.
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    /// Returns the node `id`.
    ///
    /// # Panics
    ///
    /// Panics if the instance has no such node.
    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.0]
    }

    /// Returns the edge `id`.
    ///
    /// # Panics
    ///
    /// Panics if the instance has no such edge.
    pub fn edge(&self, id: EdgeId) -> &Edge {
        &self.edges[id.0]
    }

    /// Returns the cost vector `id`.
    ///
    /// # Panics
    ///
    /// Panics if the instance has no such vector.
    pub fn vector(&self, id: VectorId) -> &[C] {
        &self.vectors[id.0]
    }

    /// Returns the matrix `id`.
    ///
    /// # Panics
    ///
    /// Panics if the instance has no such matrix.
    pub fn matrix(&self, id: MatrixId) -> &Matrix<C> {
        &self.matrices[id.0]
    }

    /// Returns the metadata of the matrix `id`.
    pub(crate) fn metadata(&self, id: MatrixId) -> &MatrixMetadata {
        &self.metadata[id.0]
    }

    /// Returns the number of options of `node`.
    ///
    /// # Panics
    ///
    /// Panics if the instance has no such node.
    pub fn domain_size(&self, node: NodeId) -> usize {
        self.vector(self.node(node).costs).len()
    }

    /// Returns the constant that takes a normalised cost back to the caller's
    /// scale. It is zero or negative.
    ///
    /// For every complete assignment, the sum over the original tables equals
    /// `offset().plus(sum)`, where `sum` is the sum over the normalised tables.
    /// This is exact for `i64` and `i128`. An `f64` sum rounds differently in
    /// the two scales, so recompute an `f64` cost from the original tables.
    pub fn offset(&self) -> C {
        self.offset.clone()
    }

    /// Returns the decimal scale of the costs: a stored cost is the real cost
    /// times 10 to this power. It is zero unless the caller set it.
    pub fn digits(&self) -> u32 {
        self.digits
    }

    /// Returns the cost of a complete assignment over the original tables,
    /// which is infinite if it makes a forbidden choice. Solvers report it as
    /// their solution's cost.
    ///
    /// It adds the nodes' costs and then the edges' costs, each in id order.
    /// The checker recomputes this sum with its own code, on purpose. Both add
    /// in the same order, so that an `f64` cost passes its exact comparison.
    pub(crate) fn total_cost(&self, options: &[usize]) -> C {
        let node_total = zip(&self.nodes, options).fold(C::ZERO, |total, (node, &option)| {
            total.plus(self.vector(node.original_costs())[option].clone())
        });
        self.edges.iter().fold(node_total, |total, edge| {
            let row = options[edge.first().index()];
            let col = options[edge.second().index()];
            total.plus(self.matrix(edge.original_matrix()).cost(row, col))
        })
    }
}
