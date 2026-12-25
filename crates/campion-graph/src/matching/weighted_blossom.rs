use std::iter::zip;

use campion_core::{Cost, HalvableCost};

use super::{
    Duals, FlatDuals, GeneralMatching, GeneralMatchingWorkspace, LargestWeightedMatching, WeightError,
    WeightedInstance, WeightedMatching,
};
use crate::assignment::fits_range;
use crate::spanning::checked_total;
use crate::{ArcId, EdgeId, Graph, NodeId, View};

use search::{Mode, Search};

mod search;

const IN_RANGE: &str = "the range check on entry covers the total of any matching";

/// The buffers of [`maximum_weight_matching`](super::maximum_weight_matching) and
/// [`maximum_cardinality_matching`](super::maximum_cardinality_matching) and their last
/// result, reused between calls.
///
/// Once a solve of the same kind has warmed it up, a workspace allocates nothing for a
/// graph with no more nodes and no more edges than it has seen, and a result replaces the
/// one before it. A refused input returns its error and leaves the previous result in
/// place. Before the first solve, its results are empty.
///
/// ```
/// use campion_graph::matching::WeightedMatchingWorkspace;
/// use campion_graph::{EdgeId, Graph};
///
/// let mut workspace = WeightedMatchingWorkspace::new();
///
/// let path = Graph::from_edges(4, &[0, 1, 2], &[1, 2, 3])?;
/// workspace.maximum_weight(&path, &[1, 10, 1])?;
/// assert_eq!(workspace.edges(), [EdgeId::new(1)]);
/// assert_eq!(workspace.weight(), 10);
///
/// workspace.maximum_cardinality(&path, &[1, 10, 1])?;
/// assert_eq!(workspace.edges(), [EdgeId::new(0), EdgeId::new(2)]);
/// assert_eq!(workspace.weight(), 2);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone)]
pub struct WeightedMatchingWorkspace<C> {
    search: Search<C>,
    /// Finds the barrier of a maximum cardinality result.
    cardinality: GeneralMatchingWorkspace,
    edges: Vec<EdgeId>,
    weight: C,
    barrier: Vec<NodeId>,
}

impl<C: HalvableCost> Default for WeightedMatchingWorkspace<C> {
    fn default() -> Self {
        Self {
            search: Search::default(),
            cardinality: GeneralMatchingWorkspace::new(),
            edges: Vec::new(),
            weight: C::ZERO,
            barrier: Vec::new(),
        }
    }
}

impl<C: HalvableCost> WeightedMatchingWorkspace<C> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Finds a matching of greatest weight, within rounding on `f64`, as
    /// [`maximum_weight_matching`](super::maximum_weight_matching) does, and keeps it here.
    pub fn maximum_weight(&mut self, graph: &Graph, weights: &[C]) -> Result<(), WeightError> {
        self.solve(graph, weights, Mode::MaximumWeight)
    }

    /// Finds a heaviest matching among the largest, within rounding on `f64`, as
    /// [`maximum_cardinality_matching`](super::maximum_cardinality_matching) does, and
    /// keeps it here.
    pub fn maximum_cardinality(&mut self, graph: &Graph, weights: &[C]) -> Result<(), WeightError> {
        self.solve(graph, weights, Mode::MaximumCardinality)?;
        self.find_barrier(graph);
        Ok(())
    }

    /// Returns, per node, the arc leaving it along its matched edge, or `None` if it is
    /// free.
    pub fn mates(&self) -> &[Option<ArcId>] {
        self.search.mates()
    }

    /// Returns the matched edges, in ascending id order.
    pub fn edges(&self) -> &[EdgeId] {
        &self.edges
    }

    /// Returns the total weight of [`edges`](Self::edges), summed in ascending id order.
    pub fn weight(&self) -> C {
        self.weight
    }

    /// Returns the Gallai-Edmonds set A of the finite edges, in ascending id order, which
    /// [`WeightedInstance::check_maximum_cardinality`] takes as proof of size. It is empty
    /// after [`maximum_weight`](Self::maximum_weight).
    pub fn barrier(&self) -> &[NodeId] {
        &self.barrier
    }

    /// Builds the certificate of the last solve, which the checks of [`WeightedInstance`]
    /// take. This allocates, and a solve does not, so a caller who needs no proof does not
    /// pay for one. [`write_duals`](Self::write_duals) gives it without allocating.
    pub fn duals(&self) -> Duals<C> {
        let mut flat = FlatDuals::new();
        self.write_duals(&mut flat);
        Duals::from(&flat)
    }

    /// Replaces the contents of `duals` with the certificate of the last solve, in the
    /// same order as [`duals`](Self::duals) gives it. Once `duals` has held a certificate
    /// at least as large, this allocates nothing.
    pub fn write_duals(&self, duals: &mut FlatDuals<C>) {
        duals.reset(self.search.doubled_nodes());
        self.search.write_blossoms(duals);
    }

    /// Returns how many stages the last solve ran. Each stage but the last grew the
    /// matching.
    pub fn stages(&self) -> u64 {
        self.search.stages()
    }

    /// Returns how many blossoms the last solve closed.
    pub fn blossoms(&self) -> u64 {
        self.search.blossoms()
    }

    pub(super) fn into_matching(self) -> WeightedMatching<C> {
        let duals = self.duals();
        WeightedMatching {
            mates: self.search.into_mates(),
            edges: self.edges,
            weight: self.weight,
            duals,
        }
    }

    pub(super) fn into_largest(mut self) -> LargestWeightedMatching<C> {
        let barrier = std::mem::take(&mut self.barrier);
        LargestWeightedMatching {
            matching: self.into_matching(),
            barrier,
        }
    }

    /// Takes the result of [`maximum_cardinality`](Self::maximum_cardinality) on negated
    /// weights, on a graph with a perfect matching, and weighs it by the original `weights`.
    ///
    /// The matching comes from the run that found the barrier. That run keeps a maximum
    /// seed, so on `i64` it is the matching of the solve. Rounding can leave an `f64` solve
    /// short of perfect, and then that run has completed it.
    pub(super) fn into_perfect(self, weights: &[C]) -> WeightedMatching<C> {
        let duals = self.duals();
        let GeneralMatching { mates, edges, .. } = self.cardinality.into_matching();
        let weight = checked_total(edges.iter().map(|edge| weights[edge.index()])).expect(IN_RANGE);
        WeightedMatching {
            mates,
            edges,
            weight,
            duals,
        }
    }

    fn solve(&mut self, graph: &Graph, weights: &[C], mode: Mode) -> Result<(), WeightError> {
        confirm_input(graph, weights)?;
        self.search.run(graph, weights, mode);
        self.collect_result(graph, weights);
        Ok(())
    }

    /// Reads the edges from the mates, as `GeneralMatchingWorkspace` does, and sums them
    /// in the order that [`recompute_cost`](campion_core::SolutionChecker::recompute_cost)
    /// does. The barrier of the last solve goes. A matching has at most n / 2 edges and a
    /// barrier as many nodes, so a warm workspace never grows here.
    fn collect_result(&mut self, graph: &Graph, weights: &[C]) {
        let nodes = graph.node_count() as usize;
        self.barrier.clear();
        self.barrier.reserve(nodes / 2);
        self.edges.clear();
        self.edges.reserve(nodes / 2);
        let forward_arcs = self.search.mates().iter().flatten().filter(|arc| arc.is_forward());
        self.edges.extend(forward_arcs.map(|arc| arc.edge()));
        self.edges.sort_unstable();
        self.weight = checked_total(self.edges.iter().map(|edge| weights[edge.index()])).expect(IN_RANGE);
    }

    /// Runs Edmonds on the finite edges, from the matching just found, and keeps the
    /// Gallai-Edmonds set of its final labels. A maximum seed leaves every search to fail,
    /// so this costs O(m α). If the seed were not maximum, this run would grow it, and the
    /// size check of the barrier would refuse the result, so the run's own edges must not
    /// replace it.
    fn find_barrier(&mut self, graph: &Graph) {
        let view = View {
            nodes: None,
            edges: Some(self.search.usable_edges()),
        };
        self.cardinality.maximum_from_in(graph, view, &self.edges);
        self.barrier.extend_from_slice(self.cardinality.barrier());
    }
}

/// Confirms that `weights` fits `graph` and is in range, and returns the instance they
/// make. Blossom ids run up to 2n in a `u32`, so this panics on a graph of 2³¹ nodes or
/// more, before anything has changed.
///
/// The rule is kW finite, for n nodes, W the largest magnitude of a usable weight, and k
/// the product of 16 and n, rounded up to a power of two. Without the stop at a zero node
/// dual, maximum cardinality duals are not bounded by the weights alone. Everything here
/// is in doubled units. Let M be the larger of 0 and the largest weight, so M ≤ W, let D
/// be the sum of deltas so far, d a node's doubled dual, and Z(x) the sum of z over the
/// blossoms that hold x.
///
/// 1. A node moves by at most each delta, so M - D ≤ d ≤ M + D, and z ≤ D. A free node has
///    been even in every stage, so d = M - D there.
/// 2. Take a simple alternating path Q, each of whose nodes is free or has its matched
///    edge on Q. Sum u(a) + u(b) + Σz ≥ w over its unmatched edges, with equality where Q
///    is tight, minus the equalities over its matched edges. Inner nodes cancel. A blossom
///    B contributes z(B) times its unmatched edges of Q less its matched ones, which is at
///    most 0. A stretch of Q inside B has one unmatched edge too many only if it starts and
///    ends with an unmatched edge. Each of those two ends is then free, or its matched edge
///    on Q leaves B, so it has no matched edge inside B. A blossom is full, with only its
///    base so placed, so no stretch has both ends like that.
/// 3. While a larger matching exists, an augmenting path of at most n - 1 edges joins two
///    free nodes, and it holds the matched edge of each of its inner nodes. Step 2 gives
///    M - D ≥ -(n - 1)W, so D ≤ nW. Call the value of D at the last augmentation D₁.
/// 4. E(x) = d(x) + Z(x) changes only while x is a top-level odd node, because a
///    blossom's delta cancels in the sum, and a blossom is born and dies with z = 0. Such a
///    node stays labelled until its stage ends, so an unlabelled x in the last stage has
///    d(x) ≤ E(x) ≤ M + D₁.
/// 5. An even node s of the last stage is a free root, or has a tight alternating path of
///    even length from one. That path ends with the matched edge of s, so step 2 applies
///    with equality, and d(s) ≤ M - D + 2(n - 1)W.
/// 6. Each delta of the last stage ends with a tight edge or a z of zero. An even node
///    tight with an unlabelled x gives D ≤ 2M + D₁ + 2nW ≤ (3n + 2)W. Two even nodes tight
///    with each other give D ≤ 2nW. An odd blossom reaching z = 0 went odd at such a
///    moment, or in a chain of blossoms with a node x in common, so D grows by at most
///    Z(x) ≤ D₁ at the start of the stage, and D ≤ (4n + 2)W. The closing delta of maximum
///    cardinality only takes positive free duals to zero.
///
/// So D ≤ (4n + 2)W always, |d| ≤ (4n + 3)W, z ≤ (4n + 2)W, and a slack stays within
/// (8n + 8)W, which is below 16nW for n ≥ 1. The total weight is at most nW / 2. Maximum
/// weight needs only 6W for its duals, because D ≤ M, but its total still needs a factor
/// of n / 2, so one rule serves both. The checks of [`WeightedInstance`] fit too, as their
/// positive terms stay within (12n + 9)W, and a blossom needs n ≥ 3.
pub(super) fn confirm_input<'a, C: Cost + Copy>(
    graph: &'a Graph,
    weights: &'a [C],
) -> Result<WeightedInstance<'a, C>, WeightError> {
    assert!(
        graph.node_count() < 1 << 31,
        "blossom ids need a graph of under 2³¹ nodes"
    );
    let instance = WeightedInstance::new(graph, weights)?;
    let usable = zip(graph.edges(), weights)
        .filter(|&(&[first, second], weight)| first != second && !weight.is_infinite())
        .map(|(_, &weight)| weight);
    if fits_range(graph.node_count(), usable) {
        Ok(instance)
    } else {
        Err(WeightError::Overflow)
    }
}
