use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::Cost;

use crate::intern::Interner;
use crate::metadata::MatrixMetadata;
use crate::model::{Edge, EdgeId, Instance, Matrix, MatrixId, Node, NodeId, VectorId};

/// The largest decimal scale of an integer instance, because 10 to this
/// power must fit in `i64`. `i128` instances keep the same limit, so that
/// every reader and the bench share one scale rule.
const MAX_DIGITS: u32 = 18;

/// The largest M_k of a lexicographic instance, 2⁴⁷, for every width: the
/// per-component range rule that [`InstanceBuilder::check_components`]
/// states.
pub(crate) const COMPONENT_LIMIT: i64 = 1 << 47;

impl<C: Cost> Instance<C> {
    /// Starts an empty instance.
    pub fn builder() -> InstanceBuilder<C> {
        InstanceBuilder {
            vectors: Interner::new(),
            matrices: Interner::new(),
            nodes: Vec::new(),
            edges: Vec::new(),
            digits: 0,
        }
    }
}

/// Collects the nodes and edges of an [`Instance`], checking each as it arrives.
///
/// Equal cost vectors and equal matrices are stored once, so edges that use
/// the same costs can share one [`MatrixId`].
#[derive(Debug)]
pub struct InstanceBuilder<C> {
    vectors: Interner<Vec<C>>,
    matrices: Interner<Matrix<C>>,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    digits: u32,
}

impl<C: Cost> InstanceBuilder<C> {
    /// Adds a node with one cost per option.
    pub fn add_node(&mut self, costs: Vec<C>) -> Result<NodeId, BuildError> {
        if costs.is_empty() {
            return Err(BuildError::EmptyDomain);
        }
        reject_invalid(&costs)?;
        let costs = VectorId(self.vectors.intern(costs));
        let id = NodeId(self.nodes.len());
        self.nodes.push(Node {
            original_costs: costs,
            costs,
            label: None,
            option_labels: None,
            edges: Vec::new(),
        });
        Ok(id)
    }

    /// Stores a matrix given in row-major order, for use by any number of edges.
    pub fn add_matrix(&mut self, rows: usize, cols: usize, costs: Vec<C>) -> Result<MatrixId, BuildError> {
        if rows.checked_mul(cols) != Some(costs.len()) {
            return Err(BuildError::MatrixSize {
                rows,
                cols,
                len: costs.len(),
            });
        }
        reject_invalid(&costs)?;
        Ok(MatrixId(self.matrices.intern(Matrix::new(rows, cols, costs))))
    }

    /// Adds an edge whose `matrix` has a row for each option of `first` and a
    /// column for each option of `second`.
    ///
    /// The edge stores its endpoints in id order, and transposes the matrix if
    /// that swaps them. Parallel edges stay separate.
    pub fn add_edge(&mut self, first: NodeId, second: NodeId, matrix: MatrixId) -> Result<EdgeId, BuildError> {
        let expected_rows = self.domain_size(first)?;
        let expected_cols = self.domain_size(second)?;
        if first == second {
            return Err(BuildError::SelfEdge(first));
        }
        let table = self
            .matrices
            .items()
            .get(matrix.0)
            .ok_or(BuildError::UnknownMatrix(matrix))?;
        if (table.rows(), table.cols()) != (expected_rows, expected_cols) {
            return Err(BuildError::MatrixShape {
                expected_rows,
                expected_cols,
                rows: table.rows(),
                cols: table.cols(),
            });
        }

        let (first, second, matrix) = if first < second {
            (first, second, matrix)
        } else {
            let transposed = table.transposed();
            (second, first, MatrixId(self.matrices.intern(transposed)))
        };
        let id = EdgeId(self.edges.len());
        self.edges.push(Edge {
            first,
            second,
            original_matrix: matrix,
            matrix,
        });
        self.nodes[first.0].edges.push(id);
        self.nodes[second.0].edges.push(id);
        Ok(id)
    }

    /// Sets the label of `node`, replacing any earlier one.
    pub fn label_node(&mut self, node: NodeId, label: String) -> Result<(), BuildError> {
        let node = self.nodes.get_mut(node.0).ok_or(BuildError::UnknownNode(node))?;
        node.label = Some(label);
        Ok(())
    }

    /// Sets one label per option of `node`, replacing any earlier ones.
    pub fn label_options(&mut self, node: NodeId, labels: Vec<String>) -> Result<(), BuildError> {
        let expected = self.domain_size(node)?;
        if labels.len() != expected {
            return Err(BuildError::OptionLabelCount {
                node,
                expected,
                found: labels.len(),
            });
        }
        self.nodes[node.0].option_labels = Some(labels);
        Ok(())
    }

    /// Checks the finite-cost range and normalises the instance.
    ///
    /// Returns [`BuildError::CostRange`] unless every sum of finite costs, in
    /// either scale and in any order, stays clear of infinity and of the
    /// saturation floor. Solvers and checkers can then add costs freely.
    ///
    /// For costs with components, such as [`Lex`](campion_core::Lex), it
    /// first returns [`BuildError::MixedWidths`] unless every finite cost has
    /// the same number of components, then checks the range rule of each
    /// component and returns [`BuildError::ComponentRange`] for the first
    /// that breaks it.
    pub fn build(mut self) -> Result<Instance<C>, BuildError> {
        // Before any span: normalising an unsafe table could take a trailing
        // component out of range.
        self.check_components()?;
        let vector_spans: Vec<_> = self.vectors.items().iter().map(|costs| Span::of(costs)).collect();
        let matrix_spans: Vec<_> = self
            .matrices
            .items()
            .iter()
            .map(|matrix| Span::of(matrix.costs()))
            .collect();

        // The check comes first: shifting an unsafe table could saturate a
        // finite cost into infinity.
        let node_spans = self
            .nodes
            .iter()
            .map(|node| vector_spans[node.original_costs.0].clone());
        let edge_spans = self
            .edges
            .iter()
            .map(|edge| matrix_spans[edge.original_matrix.0].clone());
        let offset = checked_offset(node_spans.chain(edge_spans))?;

        let normalised_vectors = normalise(&mut self.vectors, &vector_spans, |costs, shift| shifted(costs, shift));
        let normalised_matrices = normalise(&mut self.matrices, &matrix_spans, |matrix, shift| {
            Matrix::new(matrix.rows(), matrix.cols(), shifted(matrix.costs(), shift))
        });
        for node in &mut self.nodes {
            node.costs = VectorId(normalised_vectors[node.original_costs.0]);
        }
        for edge in &mut self.edges {
            edge.matrix = MatrixId(normalised_matrices[edge.original_matrix.0]);
        }

        let matrices = self.matrices.into_items();
        Ok(Instance {
            nodes: self.nodes,
            edges: self.edges,
            vectors: self.vectors.into_items(),
            metadata: matrices.iter().map(MatrixMetadata::of).collect(),
            matrices,
            offset,
            digits: self.digits,
        })
    }

    /// Returns [`BuildError::ComponentRange`] for the lowest component k of
    /// lexicographic costs whose M_k is above [`COMPONENT_LIMIT`], 2⁴⁷.
    /// Scalar costs pass.
    ///
    /// M_k is the sum, over every node vector and edge matrix, of the
    /// table's largest finite |component k|. A shared table counts once per
    /// use, and a stored table that no node or edge uses counts once,
    /// because normalisation shifts it too.
    ///
    /// The rule bounds, through the instance, what
    /// [`Lex`](campion_core::Lex) arithmetic leaves to its caller, the
    /// trailing components:
    ///
    /// - every sum of finite costs in the original scale, and the
    ///   normalisation offset, stays within M_k in component k;
    /// - each normalised entry stays within 2·M_k, since normalisation
    ///   subtracts a table's least entry, and each normalised sum within
    ///   2·M_k ≤ 2⁴⁸.
    ///
    /// The working graph of a solve starts from these normalised tables and
    /// keeps every cost it stores within its own wider working range
    /// ([`crate::working`]).
    fn check_components(&self) -> Result<(), BuildError> {
        if C::ZERO.components().is_none() {
            return Ok(());
        }
        self.check_widths()?;
        let vector_magnitudes: Vec<_> = self.vectors.items().iter().map(|costs| magnitudes(costs)).collect();
        let matrix_magnitudes: Vec<_> = self
            .matrices
            .items()
            .iter()
            .map(|matrix| magnitudes(matrix.costs()))
            .collect();
        let mut vector_uses = vec![0_usize; vector_magnitudes.len()];
        for node in &self.nodes {
            vector_uses[node.original_costs.0] += 1;
        }
        let mut matrix_uses = vec![0_usize; matrix_magnitudes.len()];
        for edge in &self.edges {
            matrix_uses[edge.original_matrix.0] += 1;
        }
        // Normalisation shifts every stored table, so one that nothing uses
        // counts once.
        let tables = (vector_magnitudes.iter().zip(vector_uses)).chain(matrix_magnitudes.iter().zip(matrix_uses));
        let mut sums: Vec<i128> = Vec::new();
        for (table, uses) in tables {
            sums.resize(sums.len().max(table.len()), 0);
            for (sum, &magnitude) in sums.iter_mut().zip(table) {
                *sum += magnitude * uses.max(1) as i128;
            }
        }
        match sums.iter().position(|&sum| sum > i128::from(COMPONENT_LIMIT)) {
            Some(component) => Err(BuildError::ComponentRange { component }),
            None => Ok(()),
        }
    }

    /// Returns [`BuildError::MixedWidths`] unless every finite cost with
    /// components has as many as the first one. Widthless costs fit any width.
    fn check_widths(&self) -> Result<(), BuildError> {
        let vectors = self.vectors.items().iter().map(Vec::as_slice);
        let matrices = self.matrices.items().iter().map(Matrix::costs);
        let mut widths = vectors
            .chain(matrices)
            .flatten()
            .filter(|cost| !cost.is_infinite())
            .filter_map(|cost| cost.components().map(<[i64]>::len))
            .filter(|&width| width > 0);
        let Some(expected) = widths.next() else {
            return Ok(());
        };
        match widths.find(|&width| width != expected) {
            Some(found) => Err(BuildError::MixedWidths { expected, found }),
            None => Ok(()),
        }
    }

    /// Returns the number of options of `node`.
    pub(crate) fn domain_size(&self, node: NodeId) -> Result<usize, BuildError> {
        let costs = self
            .nodes
            .get(node.0)
            .ok_or(BuildError::UnknownNode(node))?
            .original_costs;
        Ok(self.vectors.items()[costs.0].len())
    }
}

impl InstanceBuilder<i64> {
    /// Records the decimal scale of the costs, which [`Instance::digits`]
    /// reports. The costs themselves are not changed.
    ///
    /// Returns [`BuildError::Digits`] above 18, because 10 to the power of
    /// `digits` must fit in `i64`.
    pub fn set_digits(&mut self, digits: u32) -> Result<(), BuildError> {
        self.set_integer_digits(digits)
    }
}

impl InstanceBuilder<i128> {
    /// Records the decimal scale of the costs, as the `i64` builder's
    /// `set_digits` does, with the same limit of 18.
    pub fn set_digits(&mut self, digits: u32) -> Result<(), BuildError> {
        self.set_integer_digits(digits)
    }
}

impl<C> InstanceBuilder<C> {
    fn set_integer_digits(&mut self, digits: u32) -> Result<(), BuildError> {
        if digits > MAX_DIGITS {
            return Err(BuildError::Digits(digits));
        }
        self.digits = digits;
        Ok(())
    }
}

/// The reason [`InstanceBuilder`] refused an instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildError {
    /// A node has no options.
    EmptyDomain,
    /// A cost is NaN or negative infinity.
    InvalidCost,
    /// A matrix does not have `rows * cols` costs.
    MatrixSize { rows: usize, cols: usize, len: usize },
    /// A node id does not belong to this builder.
    UnknownNode(NodeId),
    /// A matrix id does not belong to this builder.
    UnknownMatrix(MatrixId),
    /// An edge has the same node at both ends.
    SelfEdge(NodeId),
    /// A matrix does not fit the domains of its edge's endpoints.
    MatrixShape {
        expected_rows: usize,
        expected_cols: usize,
        rows: usize,
        cols: usize,
    },
    /// A node has a different number of options and option labels.
    OptionLabelCount {
        node: NodeId,
        expected: usize,
        found: usize,
    },
    /// The finite costs are so large that a sum could reach infinity or
    /// saturate.
    CostRange,
    /// Component `component` of [`Lex`](campion_core::Lex) costs breaks the
    /// range rule: the sum over every table use, and every unused table
    /// once, of the table's largest finite |component| is above 2⁴⁷.
    ComponentRange { component: usize },
    /// Two finite costs have different widths: `expected` components in
    /// the first and `found` in a later one. A widthless
    /// [`ZERO`](campion_core::Cost::ZERO) or infinity fits every width.
    MixedWidths { expected: usize, found: usize },
    /// A decimal scale is above 18.
    Digits(u32),
}

impl Display for BuildError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDomain => write!(formatter, "a node needs at least one option"),
            Self::InvalidCost => write!(formatter, "a cost is NaN or negative infinity"),
            Self::MatrixSize { rows, cols, len } => {
                write!(
                    formatter,
                    "a matrix with {rows} rows and {cols} columns cannot have {len} costs"
                )
            }
            Self::UnknownNode(node) => write!(formatter, "node {} does not exist", node.index()),
            Self::UnknownMatrix(matrix) => write!(formatter, "matrix {} does not exist", matrix.0),
            Self::SelfEdge(node) => write!(formatter, "an edge joins node {} to itself", node.index()),
            Self::MatrixShape {
                expected_rows,
                expected_cols,
                rows,
                cols,
            } => write!(
                formatter,
                "the edge needs a matrix with {expected_rows} rows and {expected_cols} columns, \
                 but this one has {rows} rows and {cols} columns"
            ),
            Self::OptionLabelCount { node, expected, found } => write!(
                formatter,
                "node {} has {expected} options but {found} option labels",
                node.index()
            ),
            Self::CostRange => write!(formatter, "the finite costs are too large to add up safely"),
            Self::ComponentRange { component } => write!(
                formatter,
                "component {component} of the lexicographic costs sums to more than 2^47 in magnitude"
            ),
            Self::MixedWidths { expected, found } => write!(
                formatter,
                "a cost has {found} components where the earlier costs have {expected}"
            ),
            Self::Digits(digits) => write!(formatter, "{digits} digits is above the limit of {MAX_DIGITS}"),
        }
    }
}

impl Error for BuildError {}

fn reject_invalid<C: Cost>(costs: &[C]) -> Result<(), BuildError> {
    if costs.iter().all(|cost| cost.is_valid()) {
        Ok(())
    } else {
        Err(BuildError::InvalidCost)
    }
}

/// Returns the largest |component k| of the finite lexicographic `costs`,
/// for each component k, or nothing for scalar costs. A widthless cost counts
/// as zero in every component.
fn magnitudes<C: Cost>(costs: &[C]) -> Vec<i128> {
    let mut largest = Vec::new();
    for components in costs
        .iter()
        .filter(|cost| !cost.is_infinite())
        .filter_map(|cost| cost.components())
    {
        largest.resize(largest.len().max(components.len()), 0);
        for (magnitude, &component) in largest.iter_mut().zip(components) {
            *magnitude = (*magnitude).max(i128::from(component).abs());
        }
    }
    largest
}

/// How one table's finite costs sit relative to zero.
#[derive(Clone, Copy)]
struct Span<C> {
    /// What normalisation subtracts: the lowest finite cost if it is negative,
    /// otherwise zero.
    shift: C,
    /// The highest finite cost after normalisation. Infinite if that cost does
    /// not fit in the cost type.
    width: C,
}

impl<C: Cost> Span<C> {
    fn of(costs: &[C]) -> Self {
        let mut finite = costs.iter().filter(|cost| !cost.is_infinite());
        let Some(first) = finite.next() else {
            return Self {
                shift: C::ZERO,
                width: C::ZERO,
            };
        };
        let (mut lowest, mut highest) = (first, first);
        for cost in finite {
            if cost < lowest {
                lowest = cost;
            }
            if cost > highest {
                highest = cost;
            }
        }
        let shift = if *lowest < C::ZERO { lowest.clone() } else { C::ZERO };
        Self {
            width: highest.clone().minus(shift.clone()),
            shift,
        }
    }
}

/// Returns the offset of an instance with one span per table reference, or
/// [`BuildError::CostRange`] if the instance is unsafe.
///
/// Normalised sums lie between zero and the sum of the widths. Original sums
/// lie between the offset and the same top. Every term here is non-negative,
/// so a sum that overflows saturates to infinity and stays there.
fn checked_offset<C: Cost>(spans: impl Iterator<Item = Span<C>>) -> Result<C, BuildError> {
    let (mut worst, mut magnitude) = (C::ZERO, C::ZERO);
    for span in spans {
        worst = worst.plus(span.width);
        magnitude = magnitude.plus(C::ZERO.minus(span.shift));
    }
    if worst.is_infinite() || magnitude.is_infinite() {
        return Err(BuildError::CostRange);
    }
    Ok(C::ZERO.minus(magnitude))
}

/// Stores the normalised form of each table in `spans` and returns its index
/// for each original index. A table that needs no shift is its own normalised
/// form, and tables that normalise to equal costs share one entry.
fn normalise<T: Clone + PartialOrd, C: Cost>(
    tables: &mut Interner<T>,
    spans: &[Span<C>],
    shift_table: impl Fn(&T, C) -> T,
) -> Vec<usize> {
    spans
        .iter()
        .enumerate()
        .map(|(index, span)| {
            if span.shift == C::ZERO {
                return index;
            }
            let table = shift_table(&tables.items()[index], span.shift.clone());
            tables.intern(table)
        })
        .collect()
}

fn shifted<C: Cost>(costs: &[C], shift: C) -> Vec<C> {
    costs.iter().map(|cost| cost.clone().minus(shift.clone())).collect()
}

#[cfg(test)]
mod tests {
    use campion_core::{HeapLex, Lex};

    use super::*;

    const INF: i64 = i64::MAX;
    const TOP: i64 = i64::MAX - 1;

    /// Builds an instance with one node per cost vector and no edges.
    fn nodes_only<C: Cost>(vectors: Vec<Vec<C>>) -> Result<Instance<C>, BuildError> {
        let mut builder = Instance::builder();
        for costs in vectors {
            builder.add_node(costs)?;
        }
        builder.build()
    }

    /// Builds a chain with one single-option node more than there are entries
    /// in `costs`, where each edge has a 1x1 matrix with the given cost.
    fn chain(costs: &[i64]) -> Result<Instance<i64>, BuildError> {
        let mut builder = Instance::builder();
        let mut previous = builder.add_node(vec![0])?;
        for &cost in costs {
            let next = builder.add_node(vec![0])?;
            let matrix = builder.add_matrix(1, 1, vec![cost])?;
            builder.add_edge(previous, next, matrix)?;
            previous = next;
        }
        builder.build()
    }

    /// Returns every assignment of options to nodes.
    fn assignments(instance: &Instance<i64>) -> Vec<Vec<usize>> {
        let domains = (0..instance.node_count()).map(|node| instance.domain_size(NodeId::new(node)));
        domains.fold(vec![vec![]], |prefixes, size| {
            let extended = prefixes
                .iter()
                .flat_map(|prefix: &Vec<usize>| (0..size).map(|option| [prefix.as_slice(), &[option]].concat()));
            extended.collect()
        })
    }

    /// Adds up the cost of `assignment` over the tables that the two functions
    /// pick from each node and edge.
    fn total(
        instance: &Instance<i64>,
        assignment: &[usize],
        vector: impl Fn(&Node) -> VectorId,
        matrix: impl Fn(&Edge) -> MatrixId,
    ) -> i64 {
        let unary = instance.nodes().iter().zip(assignment);
        let unary = unary.map(|(node, &option)| instance.vector(vector(node))[option]);
        let binary = instance.edges().iter().map(|edge| {
            let (row, col) = (assignment[edge.first().index()], assignment[edge.second().index()]);
            instance.matrix(matrix(edge)).cost(row, col)
        });
        unary.chain(binary).fold(0, Cost::plus)
    }

    /// Checks that the two scales agree on every assignment, including which
    /// assignments are forbidden.
    fn assert_offset_recovers_original_sums(instance: &Instance<i64>) {
        for assignment in assignments(instance) {
            let original = total(instance, &assignment, Node::original_costs, Edge::original_matrix);
            let normalised = total(instance, &assignment, Node::costs, Edge::matrix);
            assert_eq!(original, instance.offset().plus(normalised), "at {assignment:?}");
        }
    }

    #[test]
    fn builds_a_labelled_instance_with_shared_matrices_and_mixed_costs() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![-4, 2, INF]).unwrap();
        let b = builder.add_node(vec![1, -1, 0]).unwrap();
        let c = builder.add_node(vec![3, 5, 7]).unwrap();
        let interference = builder
            .add_matrix(3, 3, vec![INF, 0, 0, 0, INF, 0, -2, 0, INF])
            .unwrap();
        let ab = builder.add_edge(a, b, interference).unwrap();
        let bc = builder.add_edge(b, c, interference).unwrap();
        builder.label_node(a, "t1".to_string()).unwrap();
        let options = vec!["r0".to_string(), "r1".to_string(), "spill".to_string()];
        builder.label_options(a, options.clone()).unwrap();
        let instance = builder.build().unwrap();

        assert_eq!(instance.node_count(), 3);
        assert_eq!(instance.edge_count(), 2);
        assert_eq!(instance.domain_size(a), 3);
        assert_eq!(instance.node(a).label(), Some("t1"));
        assert_eq!(instance.node(a).option_labels(), Some(options.as_slice()));
        assert_eq!(instance.node(b).label(), None);
        assert_eq!(instance.node(b).option_labels(), None);
        assert_eq!(instance.edge(ab).matrix(), instance.edge(bc).matrix());
        assert_eq!(instance.offset(), -4 - 1 - 2 - 2);
        assert_eq!(instance.vector(instance.node(a).costs()), [0, 6, INF]);
        assert_eq!(instance.matrix(instance.edge(ab).matrix()).cost(2, 0), 0);
        assert_eq!(instance.matrix(instance.edge(ab).matrix()).cost(0, 1), 2);
        assert_offset_recovers_original_sums(&instance);
    }

    #[test]
    fn every_original_and_normalised_matrix_has_its_metadata() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![0, 0]).unwrap();
        let b = builder.add_node(vec![0, 0, 0]).unwrap();
        let negative = builder.add_matrix(3, 2, vec![-1, INF, 0, 2, INF, 0]).unwrap();
        builder.add_edge(b, a, negative).unwrap();
        let instance = builder.build().unwrap();

        let edge = &instance.edges()[0];
        assert_ne!(edge.original_matrix(), edge.matrix());
        for id in [edge.original_matrix(), edge.matrix()] {
            assert_eq!(instance.metadata(id), &MatrixMetadata::of(instance.matrix(id)));
        }
        assert_eq!(instance.metadata.len(), instance.matrices.len());
    }

    #[test]
    fn empty_matrices_build_with_their_metadata() {
        for (rows, cols) in [(0, 2), (2, 0), (0, 0)] {
            let mut builder = Instance::<i64>::builder();
            let id = builder.add_matrix(rows, cols, vec![]).unwrap();
            let instance = builder.build().unwrap();

            let metadata = instance.metadata(id);
            assert!(metadata.is_zero && !metadata.has_infinity);
            assert_eq!(metadata, &MatrixMetadata::of(instance.matrix(id)));
        }
    }

    #[test]
    fn identical_tables_are_stored_once() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![1_i64, 2]).unwrap();
        let b = builder.add_node(vec![1, 2]).unwrap();
        let c = builder.add_node(vec![2, 1]).unwrap();
        let matrix = builder.add_matrix(2, 2, vec![0, 1, 2, 3]).unwrap();
        assert_eq!(builder.add_matrix(2, 2, vec![0, 1, 2, 3]), Ok(matrix));
        assert_ne!(builder.add_matrix(1, 4, vec![0, 1, 2, 3]), Ok(matrix));
        let instance = builder.build().unwrap();

        assert_eq!(instance.node(a).costs(), instance.node(b).costs());
        assert_ne!(instance.node(a).costs(), instance.node(c).costs());
    }

    #[test]
    fn normalisation_shifts_negative_tables_and_keeps_the_originals() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![-3, -1, INF]).unwrap();
        let b = builder.add_node(vec![2, 0, 1]).unwrap();
        let matrix = builder.add_matrix(3, 3, vec![-5, 0, 4, 1, 1, 1, 2, INF, 2]).unwrap();
        let edge = builder.add_edge(a, b, matrix).unwrap();
        let instance = builder.build().unwrap();

        assert_eq!(instance.vector(instance.node(a).original_costs()), [-3, -1, INF]);
        assert_eq!(instance.vector(instance.node(a).costs()), [0, 2, INF]);
        let original = instance.matrix(instance.edge(edge).original_matrix());
        assert_eq!(original.costs(), [-5, 0, 4, 1, 1, 1, 2, INF, 2]);
        let normalised = instance.matrix(instance.edge(edge).matrix());
        assert_eq!(normalised.costs(), [0, 5, 9, 6, 6, 6, 7, INF, 7]);
        assert_eq!(instance.offset(), -8);
    }

    #[test]
    fn a_shared_negative_matrix_adds_to_the_offset_once_per_edge() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![0, 0]).unwrap();
        let b = builder.add_node(vec![0, 0]).unwrap();
        let c = builder.add_node(vec![0, 0]).unwrap();
        let matrix = builder.add_matrix(2, 2, vec![-1, 0, 0, -1]).unwrap();
        builder.add_edge(a, b, matrix).unwrap();
        builder.add_edge(b, c, matrix).unwrap();
        builder.add_edge(a, c, matrix).unwrap();
        let instance = builder.build().unwrap();

        assert_eq!(instance.offset(), -3);
        assert_offset_recovers_original_sums(&instance);
    }

    #[test]
    fn a_non_negative_instance_is_its_own_normalised_form() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![2, 3]).unwrap();
        let b = builder.add_node(vec![0, INF]).unwrap();
        let matrix = builder.add_matrix(2, 2, vec![1, 2, 3, 4]).unwrap();
        let edge = builder.add_edge(a, b, matrix).unwrap();
        let instance = builder.build().unwrap();

        assert_eq!(instance.offset(), 0);
        assert_eq!(instance.node(a).costs(), instance.node(a).original_costs());
        assert_eq!(instance.edge(edge).matrix(), instance.edge(edge).original_matrix());
    }

    #[test]
    fn add_node_refuses_an_empty_domain() {
        assert_eq!(
            Instance::<i64>::builder().add_node(vec![]),
            Err(BuildError::EmptyDomain)
        );
    }

    #[test]
    fn invalid_costs_are_refused() {
        for invalid in [f64::NAN, f64::NEG_INFINITY] {
            let mut builder = Instance::builder();
            assert_eq!(builder.add_node(vec![0.0, invalid]), Err(BuildError::InvalidCost));
            assert_eq!(
                builder.add_matrix(1, 2, vec![invalid, 0.0]),
                Err(BuildError::InvalidCost)
            );
        }
    }

    #[test]
    fn add_matrix_refuses_the_wrong_number_of_costs() {
        let mut builder = Instance::<i64>::builder();
        assert_eq!(
            builder.add_matrix(2, 2, vec![0, 0, 0]),
            Err(BuildError::MatrixSize {
                rows: 2,
                cols: 2,
                len: 3
            })
        );
        assert_eq!(
            builder.add_matrix(usize::MAX, 2, vec![0, 0]),
            Err(BuildError::MatrixSize {
                rows: usize::MAX,
                cols: 2,
                len: 2
            })
        );
    }

    #[test]
    fn unknown_nodes_are_refused() {
        let mut builder = Instance::<i64>::builder();
        let node = builder.add_node(vec![0]).unwrap();
        let matrix = builder.add_matrix(1, 1, vec![0]).unwrap();
        let missing = NodeId::new(1);
        let unknown = BuildError::UnknownNode(missing);

        assert_eq!(builder.add_edge(node, missing, matrix), Err(unknown));
        assert_eq!(builder.add_edge(missing, node, matrix), Err(unknown));
        assert_eq!(builder.label_node(missing, "x".to_string()), Err(unknown));
        assert_eq!(builder.label_options(missing, vec![]), Err(unknown));
    }

    #[test]
    fn add_edge_refuses_a_matrix_of_another_builder() {
        let mut other = Instance::<i64>::builder();
        other.add_matrix(1, 1, vec![0]).unwrap();
        let foreign = other.add_matrix(1, 1, vec![1]).unwrap();

        let mut builder = Instance::<i64>::builder();
        let a = builder.add_node(vec![0]).unwrap();
        let b = builder.add_node(vec![0]).unwrap();
        assert_eq!(builder.add_edge(a, b, foreign), Err(BuildError::UnknownMatrix(foreign)));
    }

    #[test]
    fn add_edge_refuses_a_self_edge() {
        let mut builder = Instance::<i64>::builder();
        let node = builder.add_node(vec![0, 0]).unwrap();
        let matrix = builder.add_matrix(2, 2, vec![0; 4]).unwrap();
        assert_eq!(builder.add_edge(node, node, matrix), Err(BuildError::SelfEdge(node)));
    }

    #[test]
    fn add_edge_checks_the_shape_in_the_callers_orientation() {
        let mut builder = Instance::<i64>::builder();
        let two = builder.add_node(vec![0, 0]).unwrap();
        let three = builder.add_node(vec![0, 0, 0]).unwrap();
        let matrix = builder.add_matrix(2, 3, vec![0; 6]).unwrap();

        assert!(builder.add_edge(two, three, matrix).is_ok());
        assert_eq!(
            builder.add_edge(three, two, matrix),
            Err(BuildError::MatrixShape {
                expected_rows: 3,
                expected_cols: 2,
                rows: 2,
                cols: 3
            })
        );
    }

    #[test]
    fn label_options_needs_one_label_per_option() {
        let mut builder = Instance::<i64>::builder();
        let node = builder.add_node(vec![0, 0]).unwrap();
        assert_eq!(
            builder.label_options(node, vec!["only".to_string()]),
            Err(BuildError::OptionLabelCount {
                node,
                expected: 2,
                found: 1
            })
        );
    }

    #[test]
    fn range_check_stops_just_below_infinity() {
        assert!(nodes_only(vec![vec![TOP], vec![0]]).is_ok());
        assert_eq!(nodes_only(vec![vec![TOP], vec![1]]).unwrap_err(), BuildError::CostRange);
    }

    #[test]
    fn i128_range_check_stops_just_below_its_infinity() {
        assert!(nodes_only(vec![vec![i128::MAX - 1], vec![0]]).is_ok());
        assert_eq!(
            nodes_only(vec![vec![i128::MAX - 1], vec![1]]).unwrap_err(),
            BuildError::CostRange
        );
    }

    #[test]
    fn sums_beyond_i64_build_only_as_i128() {
        let half = i64::MAX / 2 + 1;
        let as_i64 = vec![vec![0, half], vec![half, 1]];
        let as_i128 = vec![vec![0, i128::from(half)], vec![i128::from(half), 1]];
        assert_eq!(nodes_only(as_i64).unwrap_err(), BuildError::CostRange);
        assert!(nodes_only(as_i128).is_ok());
    }

    #[test]
    fn range_check_counts_the_offset() {
        let instance = nodes_only(vec![vec![-TOP], vec![0]]).unwrap();
        assert_eq!(instance.offset(), -TOP);
        assert_eq!(
            nodes_only(vec![vec![-TOP], vec![-1]]).unwrap_err(),
            BuildError::CostRange
        );
        assert_eq!(nodes_only(vec![vec![i64::MIN]]).unwrap_err(), BuildError::CostRange);
    }

    #[test]
    fn range_check_counts_the_spread_of_one_table() {
        assert_eq!(
            nodes_only(vec![vec![TOP, i64::MIN]]).unwrap_err(),
            BuildError::CostRange
        );
        assert_eq!(nodes_only(vec![vec![TOP, -1]]).unwrap_err(), BuildError::CostRange);
        assert!(nodes_only(vec![vec![TOP - 1, -1]]).is_ok());
    }

    #[test]
    fn range_check_counts_a_shared_matrix_once_per_edge() {
        let half = 1 << 62;
        assert!(chain(&[half]).is_ok());
        assert!(chain(&[-half]).is_ok());
        assert_eq!(chain(&[half, half]).unwrap_err(), BuildError::CostRange);
        assert_eq!(chain(&[-half, -half]).unwrap_err(), BuildError::CostRange);
    }

    #[test]
    fn range_check_ignores_infinite_costs() {
        let instance = nodes_only(vec![vec![TOP, INF], vec![0, INF]]).unwrap();
        assert_eq!(instance.offset(), 0);
    }

    #[test]
    fn all_infinite_tables_build_an_infeasible_instance() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![INF, INF]).unwrap();
        let b = builder.add_node(vec![0]).unwrap();
        let matrix = builder.add_matrix(2, 1, vec![INF, INF]).unwrap();
        let edge = builder.add_edge(a, b, matrix).unwrap();
        let instance = builder.build().unwrap();

        assert_eq!(instance.offset(), 0);
        assert_eq!(instance.vector(instance.node(a).costs()), [INF, INF]);
        assert_eq!(instance.matrix(instance.edge(edge).matrix()).costs(), [INF, INF]);
    }

    #[test]
    fn range_check_refuses_an_f64_spread_that_overflows() {
        assert_eq!(
            nodes_only(vec![vec![f64::MAX, f64::MIN]]).unwrap_err(),
            BuildError::CostRange
        );
    }

    #[test]
    fn parallel_edges_stay_separate() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![0_i64, 0]).unwrap();
        let b = builder.add_node(vec![0, 0]).unwrap();
        let matrix = builder.add_matrix(2, 2, vec![1, 2, 3, 4]).unwrap();
        let first = builder.add_edge(a, b, matrix).unwrap();
        let second = builder.add_edge(a, b, matrix).unwrap();
        let instance = builder.build().unwrap();

        assert_ne!(first, second);
        assert_eq!(instance.edge_count(), 2);
        assert_eq!(instance.node(a).edges(), [first, second]);
        assert_eq!(instance.node(b).edges(), [first, second]);
    }

    #[test]
    fn reversing_the_endpoints_transposes_the_matrix() {
        let mut builder = Instance::builder();
        let two = builder.add_node(vec![0, 0]).unwrap();
        let three = builder.add_node(vec![0, 0, 0]).unwrap();
        let matrix = builder.add_matrix(3, 2, vec![1, 2, 3, 4, 5, -6]).unwrap();
        let transpose = builder.add_matrix(2, 3, vec![1, 3, 5, 2, 4, -6]).unwrap();
        let reversed = builder.add_edge(three, two, matrix).unwrap();
        let forward = builder.add_edge(two, three, transpose).unwrap();
        let instance = builder.build().unwrap();

        assert_eq!(instance.edges()[reversed.index()], instance.edges()[forward.index()]);
        let edge = instance.edge(reversed);
        assert_eq!((edge.first(), edge.second()), (two, three));
        assert_eq!(edge.original_matrix(), transpose);
        assert_offset_recovers_original_sums(&instance);
    }

    #[test]
    fn a_symmetric_matrix_keeps_its_id_when_reversed() {
        let mut builder = Instance::<i64>::builder();
        let a = builder.add_node(vec![0, 0]).unwrap();
        let b = builder.add_node(vec![0, 0]).unwrap();
        let matrix = builder.add_matrix(2, 2, vec![1, 2, 2, 1]).unwrap();
        let edge = builder.add_edge(b, a, matrix).unwrap();
        let instance = builder.build().unwrap();

        assert_eq!(instance.edge(edge).original_matrix(), matrix);
    }

    #[test]
    fn an_f64_instance_keeps_its_original_costs() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![-1.5, 0.25, f64::INFINITY]).unwrap();
        let b = builder.add_node(vec![0.5]).unwrap();
        let matrix = builder.add_matrix(3, 1, vec![-0.5, 1.0, f64::INFINITY]).unwrap();
        let edge = builder.add_edge(a, b, matrix).unwrap();
        let instance = builder.build().unwrap();

        let original = instance.vector(instance.node(a).original_costs());
        assert_eq!(original, [-1.5, 0.25, f64::INFINITY]);
        assert_eq!(instance.vector(instance.node(a).costs()), [0.0, 1.75, f64::INFINITY]);
        let original = instance.matrix(instance.edge(edge).original_matrix());
        assert_eq!(original.costs(), [-0.5, 1.0, f64::INFINITY]);
        assert_eq!(
            instance.matrix(instance.edge(edge).matrix()).costs(),
            [0.0, 1.5, f64::INFINITY]
        );
        assert_eq!(instance.offset(), -2.0);
    }

    #[test]
    fn an_instance_keeps_the_digits_of_its_builder() {
        let mut builder = Instance::<i64>::builder();
        builder.set_digits(MAX_DIGITS).unwrap();
        assert_eq!(builder.build().unwrap().digits(), MAX_DIGITS);

        assert_eq!(Instance::<f64>::builder().build().unwrap().digits(), 0);
    }

    #[test]
    fn digits_above_the_limit_are_refused() {
        let mut builder = Instance::<i64>::builder();
        assert_eq!(
            builder.set_digits(MAX_DIGITS + 1),
            Err(BuildError::Digits(MAX_DIGITS + 1))
        );
    }

    #[test]
    fn a_trailing_component_beyond_the_limit_is_refused() {
        let half = COMPONENT_LIMIT / 2;
        let wide = vec![Lex::new([0, half + 1]), Lex::new([1, 0])];
        assert_eq!(
            nodes_only(vec![wide.clone(), wide]).unwrap_err(),
            BuildError::ComponentRange { component: 1 }
        );
    }

    #[test]
    fn the_range_rule_covers_normalisation() {
        // Each entry fits i64, but normalising by the lowest, (−1, X), would
        // take the other to (1, −2X).
        let x = i64::MAX / 2 + 1;
        let costs = vec![Lex::new([-1, x]), Lex::new([0, -x])];
        assert_eq!(
            nodes_only(vec![costs]).unwrap_err(),
            BuildError::ComponentRange { component: 1 }
        );
    }

    #[test]
    fn the_range_rule_covers_a_matrix_that_no_edge_uses() {
        let x = i64::MAX / 2 + 1;
        let mut builder = Instance::<Lex<2>>::builder();
        builder.add_node(vec![Lex::ZERO]).unwrap();
        builder
            .add_matrix(1, 2, vec![Lex::new([-1, x]), Lex::new([0, -x])])
            .unwrap();
        assert_eq!(
            builder.build().unwrap_err(),
            BuildError::ComponentRange { component: 1 }
        );
    }

    #[test]
    fn lexicographic_costs_at_the_limit_build() {
        let lowest = Lex::new([-COMPONENT_LIMIT, COMPONENT_LIMIT, -COMPONENT_LIMIT]);
        let instance = nodes_only(vec![vec![lowest, Lex::new([0, -1, 5]), Lex::INFINITY]]).unwrap();
        assert_eq!(instance.offset(), lowest);
    }

    #[test]
    fn heap_costs_of_two_widths_are_refused() {
        let twelve = HeapLex::new(vec![1; 12]);
        let nine = HeapLex::new(vec![1; 9]);
        let refusal = nodes_only(vec![vec![HeapLex::ZERO, twelve], vec![nine, HeapLex::INFINITY]]).unwrap_err();
        assert_eq!(refusal, BuildError::MixedWidths { expected: 12, found: 9 });
    }

    /// A widthless entry in a table does not hide its other entries from the
    /// range rule.
    #[test]
    fn the_builder_bounds_components_beside_a_widthless_cost() {
        let refusal = nodes_only(vec![vec![HeapLex::new(vec![0, 1 << 50]), HeapLex::ZERO]]).unwrap_err();
        assert_eq!(refusal, BuildError::ComponentRange { component: 1 });
    }

    #[test]
    fn widthless_heap_costs_fit_beside_any_width() {
        let vectors = vec![
            vec![HeapLex::ZERO, HeapLex::new(vec![1, 5]), HeapLex::INFINITY],
            vec![HeapLex::new(vec![2, -1]), HeapLex::ZERO],
        ];
        assert!(nodes_only(vectors).is_ok());
    }
}
