use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::{Cost, Direction, SolutionChecker};

use super::{Instance, Violation};
use crate::spanning::checked_total;
use crate::{EdgeId, Graph, Mask, NodeId, View};

/// A graph with a weight per edge, which is the model that a claimed weighted matching
/// is checked against. The [module documentation](super#checking-weighted-matchings)
/// says what its checks prove, and on which cost types.
///
/// ```
/// use campion_graph::matching::{Blossom, Duals, WeightedInstance};
/// use campion_graph::{EdgeId, Graph, NodeId};
///
/// let triangle = Graph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
/// let weights = [2_i64, 2, 2];
/// let instance = WeightedInstance::new(&triangle, &weights)?;
///
/// // Every node dual is zero, so the blossom alone pays for each edge.
/// let duals = Duals {
///     doubled_nodes: vec![0, 0, 0],
///     blossoms: vec![Blossom {
///         nodes: vec![NodeId::new(0), NodeId::new(1), NodeId::new(2)],
///         dual: 2,
///     }],
/// };
///
/// assert_eq!(instance.check_maximum_weight(&[EdgeId::new(0)], &duals), Ok(()));
/// assert!(instance.check_maximum_weight(&[], &duals).is_err());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy)]
pub struct WeightedInstance<'a, C> {
    graph: &'a Graph,
    weights: &'a [C],
}

/// The dual solution offered as a certificate of a weighted matching. The
/// [module documentation](super#checking-weighted-matchings) says what it can prove.
#[derive(Debug, Clone, PartialEq)]
pub struct Duals<C> {
    /// Per node, twice its dual. Node duals of integer weights can be half-integers, so
    /// doubling keeps them exact on `i64`.
    pub doubled_nodes: Vec<C>,
    /// The blossoms, in any order.
    pub blossoms: Vec<Blossom<C>>,
}

/// An odd set of nodes with a dual of its own.
#[derive(Debug, Clone, PartialEq)]
pub struct Blossom<C> {
    /// The nodes of the blossom and of every blossom inside it, in any order.
    pub nodes: Vec<NodeId>,
    /// The dual of the blossom, which is not doubled, because it is an integer whenever
    /// the weights are.
    pub dual: C,
}

/// The [`Duals`] of a weighted matching in flat buffers, which a caller can keep and
/// [`WeightedMatchingWorkspace::write_duals`](super::WeightedMatchingWorkspace::write_duals)
/// refills without allocating once they have grown to fit. The checks that end in `_flat`
/// take it as it is, and it converts to and from [`Duals`], keeping the order of the
/// blossoms.
///
/// ```
/// use campion_graph::matching::{Blossom, Duals, FlatDuals};
/// use campion_graph::NodeId;
///
/// let duals = Duals {
///     doubled_nodes: vec![0_i64, 0, 0],
///     blossoms: vec![Blossom {
///         nodes: vec![NodeId::new(0), NodeId::new(1), NodeId::new(2)],
///         dual: 2,
///     }],
/// };
/// let flat = FlatDuals::from(&duals);
///
/// assert_eq!(flat.doubled_nodes(), [0, 0, 0]);
/// assert_eq!(flat.blossoms().next(), Some((&duals.blossoms[0].nodes[..], 2)));
/// assert_eq!(Duals::from(&flat), duals);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct FlatDuals<C> {
    doubled_nodes: Vec<C>,
    blossom_duals: Vec<C>,
    /// Per blossom, the end of its nodes in `blossom_nodes`, where the next one starts.
    blossom_ends: Vec<usize>,
    blossom_nodes: Vec<NodeId>,
}

impl<C> Default for FlatDuals<C> {
    fn default() -> Self {
        Self {
            doubled_nodes: Vec::new(),
            blossom_duals: Vec::new(),
            blossom_ends: Vec::new(),
            blossom_nodes: Vec::new(),
        }
    }
}

impl<C: Copy> FlatDuals<C> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns, per node, twice its dual, as [`Duals::doubled_nodes`] holds it.
    pub fn doubled_nodes(&self) -> &[C] {
        &self.doubled_nodes
    }

    /// Returns the nodes and the dual of each blossom, as [`Duals::blossoms`] holds them.
    pub fn blossoms(&self) -> impl ExactSizeIterator<Item = (&[NodeId], C)> + '_ {
        (0..self.blossom_count()).map(|position| self.blossom(position))
    }

    fn blossom_count(&self) -> usize {
        self.blossom_duals.len()
    }

    fn blossom(&self, position: usize) -> (&[NodeId], C) {
        (self.blossom_nodes_of(position), self.blossom_duals[position])
    }

    fn blossom_nodes_of(&self, position: usize) -> &[NodeId] {
        let start = position.checked_sub(1).map_or(0, |before| self.blossom_ends[before]);
        &self.blossom_nodes[start..self.blossom_ends[position]]
    }

    /// Replaces the contents with `doubled_nodes` and no blossoms, keeping the capacity.
    pub(super) fn reset(&mut self, doubled_nodes: &[C]) {
        self.doubled_nodes.clear();
        self.doubled_nodes.extend_from_slice(doubled_nodes);
        self.blossom_duals.clear();
        self.blossom_ends.clear();
        self.blossom_nodes.clear();
    }

    /// Adds `node` to the blossom that the next [`end_blossom`](Self::end_blossom) ends.
    pub(super) fn push_blossom_node(&mut self, node: NodeId) {
        self.blossom_nodes.push(node);
    }

    /// Ends a blossom of the nodes pushed since the last one, with `dual`.
    pub(super) fn end_blossom(&mut self, dual: C) {
        self.blossom_duals.push(dual);
        self.blossom_ends.push(self.blossom_nodes.len());
    }
}

impl<C: Copy> From<&Duals<C>> for FlatDuals<C> {
    fn from(duals: &Duals<C>) -> Self {
        let mut flat = Self::new();
        flat.reset(&duals.doubled_nodes);
        for Blossom { nodes, dual } in &duals.blossoms {
            flat.blossom_nodes.extend_from_slice(nodes);
            flat.end_blossom(*dual);
        }
        flat
    }
}

impl<C: Copy> From<&FlatDuals<C>> for Duals<C> {
    fn from(flat: &FlatDuals<C>) -> Self {
        let blossoms = flat.blossoms().map(|(nodes, dual)| Blossom {
            nodes: nodes.to_vec(),
            dual,
        });
        Self {
            doubled_nodes: flat.doubled_nodes.clone(),
            blossoms: blossoms.collect(),
        }
    }
}

impl<'a, C: Cost + Copy> WeightedInstance<'a, C> {
    /// Confirms that `weights` holds one valid weight per edge of `graph`. Any finite
    /// weight is accepted, and a check reports a weight too large to compute with as
    /// [`Violation::SlackRange`].
    pub fn new(graph: &'a Graph, weights: &'a [C]) -> Result<Self, WeightError> {
        let edges = graph.edge_count() as usize;
        if weights.len() != edges {
            return Err(WeightError::WeightCount {
                edges,
                weights: weights.len(),
            });
        }
        if let Some(position) = weights.iter().position(|weight| !weight.is_valid()) {
            return Err(WeightError::InvalidWeight {
                edge: EdgeId::new(position as u32),
            });
        }
        Ok(Self { graph, weights })
    }

    /// Checks that `edges` is a matching of greatest weight, of any size, with `duals`
    /// as the certificate. Every node dual must be non-negative, and every free node
    /// must have a dual of zero. The
    /// [module documentation](super#checking-weighted-matchings) gives the other
    /// conditions and says why they suffice. On `i64` this is a proof, and on `f64` only
    /// when the arithmetic is exact, as that documentation says.
    pub fn check_maximum_weight(&self, edges: &[EdgeId], duals: &Duals<C>) -> Result<(), Violation> {
        self.check_maximum_weight_flat(edges, &FlatDuals::from(duals))
    }

    /// Checks as [`check_maximum_weight`](Self::check_maximum_weight) does, with the
    /// duals in flat form.
    pub fn check_maximum_weight_flat(&self, edges: &[EdgeId], duals: &FlatDuals<C>) -> Result<(), Violation> {
        self.confirm_well_formed(edges, duals)?;
        let is_negative = |dual: &C| *dual < C::ZERO;
        if let Some(position) = duals.doubled_nodes.iter().position(is_negative) {
            return Err(Violation::NegativeNodeDual {
                node: NodeId::new(position as u32),
            });
        }
        self.confirm_complementary(edges, duals, C::ZERO)
    }

    /// Checks that `edges` is a heaviest matching among the largest, with `duals` and
    /// `barrier` as the certificate. Node duals may be negative, and every free node must
    /// carry the smaller of zero and the lowest node dual.
    ///
    /// Those duals say nothing about size, so `barrier` must prove that no matching of
    /// the finite edges is larger, as [`Instance::check_barrier`] does. The
    /// [module documentation](super#checking-weighted-matchings) gives the other
    /// conditions, says why they suffice, and shows a matching that needs the barrier. On
    /// `i64` this is a proof, and on `f64` only when the arithmetic is exact, as that
    /// documentation says.
    pub fn check_maximum_cardinality(
        &self,
        edges: &[EdgeId],
        duals: &Duals<C>,
        barrier: &[NodeId],
    ) -> Result<(), Violation> {
        self.check_maximum_cardinality_flat(edges, &FlatDuals::from(duals), barrier)
    }

    /// Checks as [`check_maximum_cardinality`](Self::check_maximum_cardinality) does, with
    /// the duals in flat form.
    pub fn check_maximum_cardinality_flat(
        &self,
        edges: &[EdgeId],
        duals: &FlatDuals<C>,
        barrier: &[NodeId],
    ) -> Result<(), Violation> {
        self.confirm_well_formed(edges, duals)?;
        let lower = |lowest: C, &dual: &C| if dual < lowest { dual } else { lowest };
        let free_dual = duals.doubled_nodes.iter().fold(C::ZERO, lower);
        self.confirm_complementary(edges, duals, free_dual)?;
        self.on_finite_edges(|instance| instance.check_barrier(edges, barrier))
    }

    /// Checks that `edges` is a perfect matching of least weight, with `duals` as the
    /// certificate. These are duals of the negated weights, which is what
    /// [`minimum_weight_perfect_matching`](super::minimum_weight_perfect_matching) returns.
    /// Node duals may have any sign, and no node is free. The
    /// [module documentation](super#checking-weighted-matchings) gives the other conditions
    /// and says why they suffice. On `i64` this is a proof, and on `f64` only when the
    /// arithmetic is exact, as that documentation says.
    pub fn check_minimum_perfect(&self, edges: &[EdgeId], duals: &Duals<C>) -> Result<(), Violation> {
        self.check_minimum_perfect_flat(edges, &FlatDuals::from(duals))
    }

    /// Checks as [`check_minimum_perfect`](Self::check_minimum_perfect) does, with the
    /// duals in flat form.
    pub fn check_minimum_perfect_flat(&self, edges: &[EdgeId], duals: &FlatDuals<C>) -> Result<(), Violation> {
        self.confirm_well_formed(edges, duals)?;
        let nodes = self.graph.node_count() as usize;
        if 2 * edges.len() != nodes {
            return Err(Violation::NotPerfect {
                matching: edges.len(),
                nodes,
            });
        }
        self.confirm_slacks(&self.matched_flags(edges), duals, |weight| weight)?;
        self.confirm_full(edges, duals)
    }

    /// Checks that no matching of the finite edges covers every node, with `barrier` as
    /// the certificate, as [`Instance::check_no_perfect_matching`] does. This counts nodes
    /// and never adds a weight, so it is a proof on `f64` too.
    pub fn check_no_perfect_matching(&self, barrier: &[NodeId]) -> Result<(), Violation> {
        self.on_finite_edges(|instance| instance.check_no_perfect_matching(barrier))
    }

    /// Runs `check` on the graph of the finite edges.
    fn on_finite_edges(&self, check: impl FnOnce(Instance<'_>) -> Result<(), Violation>) -> Result<(), Violation> {
        let finite_edges = self.finite_edges();
        let view = View {
            nodes: None,
            edges: Some(&finite_edges),
        };
        check(Instance::in_view(self.graph, view).expect("the mask has a flag per edge"))
    }

    pub(super) fn finite_edges(&self) -> Mask {
        let mut mask = Mask::showing_all(self.graph.edge_count());
        for (position, weight) in self.weights.iter().enumerate() {
            if weight.is_infinite() {
                mask.hide(position);
            }
        }
        mask
    }

    /// Confirms what does not depend on the mode: `edges` is a matching of finite edges,
    /// and `duals` has the right shape, in range.
    fn confirm_well_formed(&self, edges: &[EdgeId], duals: &FlatDuals<C>) -> Result<(), Violation> {
        self.confirm_matching(edges)?;
        self.confirm_node_duals(&duals.doubled_nodes)?;
        self.confirm_blossoms(duals)?;
        confirm_laminar(self.graph.node_count(), duals)
    }

    fn confirm_matching(&self, edges: &[EdgeId]) -> Result<(), Violation> {
        Instance::new(self.graph).confirm_matching(edges)?;
        match edges.iter().find(|edge| self.weights[edge.index()].is_infinite()) {
            Some(&edge) => Err(Violation::ForbiddenEdge { edge }),
            None => Ok(()),
        }
    }

    fn confirm_node_duals(&self, doubled_nodes: &[C]) -> Result<(), Violation> {
        let expected = self.graph.node_count();
        if doubled_nodes.len() != expected as usize {
            return Err(Violation::NodeDualCount {
                expected,
                duals: doubled_nodes.len(),
            });
        }
        match doubled_nodes.iter().position(|&dual| !is_finite(dual)) {
            Some(position) => Err(Violation::NodeDualRange {
                node: NodeId::new(position as u32),
            }),
            None => Ok(()),
        }
    }

    /// Confirms that each blossom holds an odd number of distinct known nodes, at least
    /// 3, and a dual in range that is not negative.
    fn confirm_blossoms(&self, duals: &FlatDuals<C>) -> Result<(), Violation> {
        let mut is_member = vec![false; self.graph.node_count() as usize];
        for (position, (nodes, dual)) in duals.blossoms().enumerate() {
            if !is_finite(dual) {
                return Err(Violation::BlossomDualRange { blossom: position });
            }
            if dual < C::ZERO {
                return Err(Violation::NegativeBlossomDual { blossom: position });
            }
            if nodes.len() < 3 || nodes.len() % 2 == 0 {
                return Err(Violation::BlossomSize {
                    blossom: position,
                    nodes: nodes.len(),
                });
            }
            for &node in nodes {
                let mark = is_member.get_mut(node.index()).ok_or(Violation::UnknownNode { node })?;
                if *mark {
                    return Err(Violation::RepeatedNode { node });
                }
                *mark = true;
            }
            unmark(&mut is_member, nodes);
        }
        Ok(())
    }

    /// Confirms conditions 2 to 4 of the
    /// [module documentation](super#checking-weighted-matchings), on a well-formed claim
    /// whose free nodes must carry the doubled dual `free_dual`.
    fn confirm_complementary(&self, edges: &[EdgeId], duals: &FlatDuals<C>, free_dual: C) -> Result<(), Violation> {
        // A weight whose negation saturates makes a slack infinite, so it fails too.
        self.confirm_slacks(&self.matched_flags(edges), duals, |weight| C::ZERO.minus(weight))?;
        self.confirm_free_nodes(edges, &duals.doubled_nodes, free_dual)?;
        self.confirm_full(edges, duals)
    }

    fn matched_flags(&self, edges: &[EdgeId]) -> Vec<bool> {
        let mut is_matched = vec![false; self.graph.edge_count() as usize];
        for edge in edges {
            is_matched[edge.index()] = true;
        }
        is_matched
    }

    /// Confirms condition 2 of the
    /// [module documentation](super#checking-weighted-matchings). The problem that the
    /// duals solve weighs an edge at the negation of `lost_weight` of its weight.
    fn confirm_slacks(
        &self,
        is_matched: &[bool],
        duals: &FlatDuals<C>,
        lost_weight: impl Fn(C) -> C,
    ) -> Result<(), Violation> {
        let shared = self.shared_blossom_duals(duals);
        for (position, &[first, second]) in self.graph.edges().iter().enumerate() {
            let weight = self.weights[position];
            if first == second || weight.is_infinite() {
                continue;
            }
            let edge = EdgeId::new(position as u32);
            let lost = lost_weight(weight);
            let terms = [
                duals.doubled_nodes[first.index()],
                duals.doubled_nodes[second.index()],
                shared[position],
                shared[position],
                lost,
                lost,
            ];
            let slack = checked_total(terms.into_iter()).ok_or(Violation::SlackRange { edge })?;
            if slack < C::ZERO {
                return Err(Violation::NegativeSlack { edge });
            }
            if is_matched[position] && slack != C::ZERO {
                return Err(Violation::SlackOnMatched { edge });
            }
        }
        Ok(())
    }

    /// Returns, per edge, the total dual of the blossoms that hold both its ends. A
    /// total that saturates is infinite, and the slack refuses it. Duals are not
    /// negative here, so a total cannot saturate and then come back.
    fn shared_blossom_duals(&self, duals: &FlatDuals<C>) -> Vec<C> {
        let mut shared = vec![C::ZERO; self.graph.edge_count() as usize];
        let mut is_member = vec![false; self.graph.node_count() as usize];
        for (nodes, dual) in duals.blossoms() {
            mark(&mut is_member, nodes);
            for &node in nodes {
                for &arc in self.graph.arcs(node) {
                    let head = self.graph.head(arc);
                    // The lower end alone counts an edge, and a self-loop never counts.
                    if node < head && is_member[head.index()] {
                        let total = &mut shared[arc.edge().index()];
                        *total = total.plus(dual);
                    }
                }
            }
            unmark(&mut is_member, nodes);
        }
        shared
    }

    fn confirm_free_nodes(&self, edges: &[EdgeId], doubled_nodes: &[C], free_dual: C) -> Result<(), Violation> {
        let mut is_covered = vec![false; doubled_nodes.len()];
        for node in edges.iter().flat_map(|&edge| self.graph.ends(edge)) {
            is_covered[node.index()] = true;
        }
        let is_wrong = |(position, &dual): (usize, &C)| !is_covered[position] && dual != free_dual;
        match doubled_nodes.iter().enumerate().position(is_wrong) {
            Some(position) => Err(Violation::FreeNodeDual {
                node: NodeId::new(position as u32),
            }),
            None => Ok(()),
        }
    }

    /// Confirms that each blossom with a positive dual holds as many matched edges as
    /// an odd set can.
    fn confirm_full(&self, edges: &[EdgeId], duals: &FlatDuals<C>) -> Result<(), Violation> {
        let mut is_member = vec![false; self.graph.node_count() as usize];
        for (position, (nodes, dual)) in duals.blossoms().enumerate() {
            if dual <= C::ZERO {
                continue;
            }
            mark(&mut is_member, nodes);
            let is_inside = |edge: &&EdgeId| self.graph.ends(**edge).iter().all(|end| is_member[end.index()]);
            let matched_inside = edges.iter().filter(is_inside).count();
            unmark(&mut is_member, nodes);
            if matched_inside != (nodes.len() - 1) / 2 {
                return Err(Violation::NotFull { blossom: position });
            }
        }
        Ok(())
    }
}

/// Decides whether a claimed set of edges is a matching of finite edges, and returns its
/// weight, summed in ascending id order. This does not prove the matching optimal:
/// [`WeightedInstance::check_maximum_weight`],
/// [`WeightedInstance::check_maximum_cardinality`] and
/// [`WeightedInstance::check_minimum_perfect`] are the checks that do, and on `f64` only as
/// the [module documentation](super#checking-weighted-matchings) says. Its direction is
/// that of a maximum-weight matching, because it accepts any matching; the minimum
/// perfect matching runs the other way.
impl<C: Cost + Copy> SolutionChecker for WeightedInstance<'_, C> {
    type Cost = C;
    type Assignment = Vec<EdgeId>;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Maximise
    }

    fn recompute_cost(&self, matching: &Vec<EdgeId>) -> Result<C, Violation> {
        self.confirm_matching(matching)?;
        let mut sorted = matching.clone();
        sorted.sort_unstable();
        checked_total(sorted.iter().map(|edge| self.weights[edge.index()])).ok_or(Violation::TotalRange)
    }
}

fn is_finite<C: Cost + Copy>(cost: C) -> bool {
    cost.is_valid() && !cost.is_infinite()
}

fn mark(is_member: &mut [bool], nodes: &[NodeId]) {
    for node in nodes {
        is_member[node.index()] = true;
    }
}

fn unmark(is_member: &mut [bool], nodes: &[NodeId]) {
    for node in nodes {
        is_member[node.index()] = false;
    }
}

/// Confirms that any two of `blossoms`, whose nodes are known and distinct, are disjoint
/// or nest strictly. Going up in size, a blossom must swallow whole each blossom that it
/// touches, and nothing of the same size.
fn confirm_laminar<C: Copy>(node_count: u32, duals: &FlatDuals<C>) -> Result<(), Violation> {
    let mut by_size: Vec<usize> = (0..duals.blossom_count()).collect();
    by_size.sort_by_key(|&position| duals.blossom_nodes_of(position).len());

    let mut outermost: Vec<Option<usize>> = vec![None; node_count as usize];
    let mut nodes_swallowed = vec![0; duals.blossom_count()];
    for &outer in &by_size {
        let nodes = duals.blossom_nodes_of(outer);
        for inner in nodes.iter().filter_map(|node| outermost[node.index()]) {
            nodes_swallowed[inner] += 1;
        }
        for node in nodes {
            if let Some(inner) = outermost[node.index()] {
                let size = duals.blossom_nodes_of(inner).len();
                if nodes_swallowed[inner] != size || size == nodes.len() {
                    return Err(Violation::NotLaminar {
                        first: inner.min(outer),
                        second: inner.max(outer),
                    });
                }
            }
            outermost[node.index()] = Some(outer);
        }
    }
    Ok(())
}

/// The reason weights do not fit a graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeightError {
    /// The weight slice does not have one weight per edge.
    WeightCount { edges: usize, weights: usize },
    /// The edge's weight is NaN or negative infinity.
    InvalidWeight { edge: EdgeId },
    /// The weights could reach the end of the cost range. Only a solver refuses this, as
    /// the [module documentation](super#range) says.
    Overflow,
}

impl Display for WeightError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WeightCount { edges, weights } => {
                write!(formatter, "the graph has {edges} edges but {weights} weights")
            }
            Self::InvalidWeight { edge } => write!(formatter, "edge {} has an invalid weight", edge.index()),
            Self::Overflow => write!(formatter, "the weights could reach the end of the cost range"),
        }
    }
}

impl Error for WeightError {}
