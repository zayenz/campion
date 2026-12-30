//! The `campion::graph` part of the bridge.
//!
//! Node, edge and arc ids cross as plain `uint32_t` values, and a mate crosses as an
//! `int64_t` arc id, with -1 for a free node, because every `uint32_t` is an arc id.
//! Each cost type has its own result types, and each solve is overloaded on the cost
//! span.
//!
//! Every result is the one Rust computes, by the same arithmetic in the same order,
//! so it matches Rust's exactly for both cost types. On `i64` it is exact, and so is
//! every matching that weighs nothing. On `f64` it rounds as Rust's does: a forest
//! total is exact when the forest's weights are integers whose magnitudes sum to less
//! than 2^53, and the flow, cut, assignment, weighted matching and arborescence pages say
//! when their values are exact and their results optimal.

use campion_graph::{ArcId, EdgeId, NodeId, arborescence, assignment, cut, cut_tree, flow, matching, spanning};

pub mod assignments;
pub mod circulation;
pub mod classics;
pub mod cliques;
pub mod edge_colouring;
pub mod measures;
pub mod orders;
pub mod planarity;

impl From<campion_graph::GraphError> for ffi::GraphError {
    fn from(error: campion_graph::GraphError) -> Self {
        use campion_graph::GraphError as Refusal;

        match error {
            Refusal::UnknownNode { .. } => Self::UnknownNode,
            Refusal::EndpointCounts { .. } => Self::EndpointCounts,
            Refusal::TooManyEdges => Self::TooManyEdges,
            Refusal::TooManyNodes => unreachable!("a uint32_t node count always fits"),
        }
    }
}

/// Returns edge ids as the `uint32_t` values C++ reads.
fn edge_ids(edges: &[EdgeId]) -> Vec<u32> {
    edges.iter().map(|edge| edge.index() as u32).collect()
}

impl From<spanning::ForestError> for ffi::ForestError {
    fn from(error: spanning::ForestError) -> Self {
        use spanning::ForestError as Refusal;

        match error {
            Refusal::WeightCount { .. } => Self::WeightCount,
            Refusal::InvalidWeight { .. } => Self::InvalidWeight,
            Refusal::Overflow => Self::Overflow,
        }
    }
}

impl From<flow::FlowError> for ffi::FlowError {
    fn from(error: flow::FlowError) -> Self {
        use flow::FlowError as Refusal;

        match error {
            Refusal::CapacityCount { .. } => Self::CapacityCount,
            Refusal::InvalidCapacity { .. } => Self::InvalidCapacity,
            Refusal::UnknownNode { .. } => Self::UnknownNode,
            Refusal::SameTerminals { .. } => Self::SameTerminals,
            Refusal::Overflow => Self::Overflow,
        }
    }
}

impl From<cut::CutError> for ffi::CutError {
    fn from(error: cut::CutError) -> Self {
        use cut::CutError as Refusal;

        match error {
            Refusal::WeightCount { .. } => Self::WeightCount,
            Refusal::InvalidWeight { .. } => Self::InvalidWeight,
            Refusal::TooFewNodes { .. } => Self::TooFewNodes,
            Refusal::Overflow => Self::Overflow,
        }
    }
}

impl From<cut_tree::CutTreeError> for ffi::CutTreeError {
    fn from(error: cut_tree::CutTreeError) -> Self {
        use cut_tree::CutTreeError as Refusal;

        match error {
            Refusal::WeightCount { .. } => Self::WeightCount,
            Refusal::InvalidWeight { .. } => Self::InvalidWeight,
            Refusal::Overflow => Self::Overflow,
        }
    }
}

/// The two maximum flow solvers of a C++ flow workspace, each with its own buffers so
/// that switching between them keeps both warm, and the last result's infinite path as
/// C++ reads it.
struct FlowSolvers<C> {
    dinic: flow::FlowWorkspace<C>,
    push_relabel: flow::PushRelabelWorkspace<C>,
    /// Which solver holds the last result.
    last: FlowSolver,
    path: Vec<u32>,
}

#[derive(Clone, Copy)]
enum FlowSolver {
    Dinic,
    PushRelabel,
}

impl<C: campion_core::Cost + Copy> FlowSolvers<C> {
    fn new() -> Self {
        Self {
            dinic: flow::FlowWorkspace::new(),
            push_relabel: flow::PushRelabelWorkspace::new(),
            last: FlowSolver::Dinic,
            path: Vec::new(),
        }
    }

    /// Solves `instance`, on a graph of `node_count` nodes, with `algorithm`, and copies
    /// the path of an infeasible outcome into `self.path`, whose buffer is reused.
    fn maximum_flow(
        &mut self,
        instance: &flow::Instance<'_, C>,
        node_count: u32,
        algorithm: ffi::FlowAlgorithm,
    ) -> ffi::FlowStatus {
        use ffi::FlowAlgorithm as Algorithm;

        let (status, last) = match algorithm {
            Algorithm::Dinic => (self.dinic.maximum_flow(instance), FlowSolver::Dinic),
            Algorithm::PushRelabel => (
                self.push_relabel.maximum_flow(instance, flow::Selection::HighestLabel),
                FlowSolver::PushRelabel,
            ),
            Algorithm::PushRelabelFifo => (
                self.push_relabel.maximum_flow(instance, flow::Selection::Fifo),
                FlowSolver::PushRelabel,
            ),
        };
        self.last = last;
        self.path.clear();
        // A path visits each node at most once. Reserving for every node, as the
        // workspaces do for their own paths, keeps a later solve from allocating.
        self.path.reserve(node_count as usize);
        let infinite_path = match self.last {
            FlowSolver::Dinic => self.dinic.infinite_path(),
            FlowSolver::PushRelabel => self.push_relabel.infinite_path(),
        };
        self.path.extend(infinite_path.iter().map(|arc| arc.index() as u32));
        match status {
            flow::FlowStatus::Optimal => ffi::FlowStatus::Optimal,
            flow::FlowStatus::Infeasible => ffi::FlowStatus::Infeasible,
        }
    }

    fn flows(&self) -> &[C] {
        match self.last {
            FlowSolver::Dinic => self.dinic.flows(),
            FlowSolver::PushRelabel => self.push_relabel.flows(),
        }
    }

    fn value(&self) -> C {
        match self.last {
            FlowSolver::Dinic => self.dinic.value(),
            FlowSolver::PushRelabel => self.push_relabel.value(),
        }
    }

    fn closest_to_source(&self) -> &[bool] {
        match self.last {
            FlowSolver::Dinic => self.dinic.closest_to_source(),
            FlowSolver::PushRelabel => self.push_relabel.closest_to_source(),
        }
    }

    fn closest_to_sink(&self) -> &[bool] {
        match self.last {
            FlowSolver::Dinic => self.dinic.closest_to_sink(),
            FlowSolver::PushRelabel => self.push_relabel.closest_to_sink(),
        }
    }

    fn is_cut_unique(&self) -> bool {
        match self.last {
            FlowSolver::Dinic => self.dinic.is_cut_unique(),
            FlowSolver::PushRelabel => self.push_relabel.is_cut_unique(),
        }
    }

    fn phases(&self) -> u32 {
        match self.last {
            FlowSolver::Dinic => self.dinic.phases(),
            FlowSolver::PushRelabel => self.push_relabel.phases(),
        }
    }
}

impl From<campion_graph::SidesError> for ffi::SidesError {
    fn from(error: campion_graph::SidesError) -> Self {
        use campion_graph::SidesError as Refusal;

        match error {
            Refusal::NodeCount { .. } => Self::FlagCount,
            Refusal::EdgeInsideSide { .. } => Self::EdgeInsideSide,
            Refusal::View(_) => unreachable!("no view crosses the bridge"),
        }
    }
}

impl From<assignment::AssignmentError> for ffi::AssignmentError {
    fn from(error: assignment::AssignmentError) -> Self {
        use assignment::AssignmentError as Refusal;
        use campion_graph::SidesError;

        match error {
            Refusal::CostCount { .. } => Self::CostCount,
            Refusal::InvalidCost { .. } => Self::InvalidCost,
            Refusal::Sides(SidesError::NodeCount { .. }) => Self::FlagCount,
            Refusal::Sides(SidesError::EdgeInsideSide { .. }) => Self::EdgeInsideSide,
            Refusal::Sides(SidesError::View(_)) => unreachable!("no view crosses the bridge"),
            Refusal::TooManyNodes { .. } => Self::TooManyNodes,
            Refusal::Overflow => Self::Overflow,
        }
    }
}

impl From<matching::WeightError> for ffi::WeightError {
    fn from(error: matching::WeightError) -> Self {
        use matching::WeightError as Refusal;

        match error {
            Refusal::WeightCount { .. } => Self::WeightCount,
            Refusal::InvalidWeight { .. } => Self::InvalidWeight,
            Refusal::Overflow => Self::Overflow,
        }
    }
}

impl From<arborescence::ArborescenceError> for ffi::ArborescenceError {
    fn from(error: arborescence::ArborescenceError) -> Self {
        use arborescence::ArborescenceError as Refusal;

        match error {
            Refusal::WeightCount { .. } => Self::WeightCount,
            Refusal::InvalidWeight { .. } => Self::InvalidWeight,
            Refusal::UnknownRoot { .. } => Self::UnknownRoot,
            Refusal::Overflow => Self::Overflow,
        }
    }
}

/// Returns node ids as the `uint32_t` values C++ reads.
fn node_ids(nodes: &[NodeId]) -> Vec<u32> {
    nodes.iter().map(|node| node.index() as u32).collect()
}

/// Returns a mate as the `int64_t` arc id C++ reads, or -1 for a free node.
fn mate_id(mate: &Option<ArcId>) -> i64 {
    mate.map_or(-1, |arc| arc.index() as i64)
}

/// Copies `nodes` into `buffer`, which keeps room for `capacity` of them, so that a
/// later copy of no more allocates nothing.
fn copy_nodes(buffer: &mut Vec<u32>, nodes: &[NodeId], capacity: usize) {
    buffer.clear();
    buffer.reserve(capacity);
    buffer.extend(nodes.iter().map(|node| node.index() as u32));
}

/// The mates and edges of a workspace's matching, copied into buffers that it reuses.
#[derive(Default)]
struct MatchingArrays {
    mates: Vec<i64>,
    edges: Vec<u32>,
}

impl MatchingArrays {
    /// Copies a matching of `mates.len()` nodes in. A matching has at most one edge per
    /// two nodes, so keeping room for that many lets a later copy of a matching of no
    /// more nodes allocate nothing.
    fn copy(&mut self, mates: &[Option<ArcId>], edges: &[EdgeId]) {
        self.mates.clear();
        self.mates.reserve(mates.len());
        self.mates.extend(mates.iter().map(mate_id));
        self.edges.clear();
        self.edges.reserve(mates.len() / 2);
        self.edges.extend(edges.iter().map(|edge| edge.index() as u32));
    }
}

/// Returns whether the weighted blossom can solve a graph of `node_count` nodes. Rust
/// panics on a larger one, because a blossom needs an id that fits in a `u32`.
fn fits_blossom_ids(node_count: u32) -> bool {
    node_count < 1 << 31
}

/// Refuses a graph too large for the weighted blossom, before Rust panics on it.
fn confirm_blossom_ids(graph: &campion_graph::Graph) -> Result<(), ffi::WeightError> {
    if fits_blossom_ids(graph.node_count()) {
        Ok(())
    } else {
        Err(ffi::WeightError::TooManyNodes)
    }
}

/// Copies the last result of `solver` into `matching` and `barrier`. A barrier has
/// as many nodes as the matching has edges, at most, so it keeps room for that many.
fn copy_weighted<C: campion_core::HalvableCost>(
    solver: &matching::WeightedMatchingWorkspace<C>,
    matching: &mut MatchingArrays,
    barrier: &mut Vec<u32>,
) {
    matching.copy(solver.mates(), solver.edges());
    copy_nodes(barrier, solver.barrier(), solver.mates().len() / 2);
}

/// The duals of a weighted matching, flattened into arrays. Blossom `i` holds the
/// nodes `blossom_nodes[blossom_offsets[i]..blossom_offsets[i + 1]]`.
#[derive(Clone)]
struct FlatDuals<C> {
    doubled_nodes: Vec<C>,
    blossom_nodes: Vec<u32>,
    blossom_offsets: Vec<usize>,
    blossom_duals: Vec<C>,
}

impl<C> FlatDuals<C> {
    /// Returns the duals of no nodes and no blossoms.
    fn empty() -> Self {
        let none = matching::Duals {
            doubled_nodes: Vec::new(),
            blossoms: Vec::new(),
        };
        none.into()
    }
}

impl<C> From<matching::Duals<C>> for FlatDuals<C> {
    fn from(duals: matching::Duals<C>) -> Self {
        let mut flat = Self {
            doubled_nodes: duals.doubled_nodes,
            blossom_nodes: Vec::new(),
            blossom_offsets: vec![0],
            blossom_duals: Vec::with_capacity(duals.blossoms.len()),
        };
        for blossom in duals.blossoms {
            flat.blossom_nodes
                .extend(blossom.nodes.iter().map(|node| node.index() as u32));
            flat.blossom_offsets.push(flat.blossom_nodes.len());
            flat.blossom_duals.push(blossom.dual);
        }
        flat
    }
}

#[diplomat::bridge]
#[allow(
    clippy::needless_lifetimes,
    reason = "Diplomat requires named lifetimes on borrowed returns"
)]
#[diplomat::abi_rename = "campion_graph_{0}"]
#[diplomat::attr(auto, namespace = "graph")]
pub mod ffi {
    use campion_core::Cost;
    use campion_graph::arborescence::ArborescenceOutcome;
    use campion_graph::assignment::AssignmentOutcome;
    use campion_graph::cut::CutOutcome;
    use campion_graph::matching::PerfectMatchingOutcome;
    use campion_graph::{NodeId, Sides, View, arborescence, assignment, cut, cut_tree, flow, matching, scc, spanning};

    use super::{
        FlatDuals, FlowSolvers, MatchingArrays, confirm_blossom_ids, copy_nodes, copy_weighted, edge_ids, mate_id,
        node_ids,
    };
    use crate::guarded;

    /// Why `Graph::create` or `Digraph::create` refused its input.
    pub enum GraphError {
        /// An end of an edge is not below the node count.
        UnknownNode,
        /// `sources` and `targets` have different lengths.
        EndpointCounts,
        /// There are more than 2^31 - 1 edges.
        TooManyEdges,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Why `minimum_spanning_forest` returned no forest.
    ///
    /// To forbid an edge, use `INF` as an `int64_t` weight and
    /// `std::numeric_limits<double>::infinity()` as a `double` weight. `INF` in a
    /// `double` span is an ordinary large number.
    #[diplomat::attr(
        cpp,
        custom_extra_code(
            source = "/// The `int64_t` weight that forbids an edge.\ninline constexpr int64_t INF = INT64_MAX;",
            location = "post_def_block"
        )
    )]
    pub enum ForestError {
        /// The weight span does not have one weight per edge.
        WeightCount,
        /// A weight is NaN or negative infinity.
        InvalidWeight,
        /// The forest's non-negative weights, or the magnitudes of its negative
        /// weights, sum to the magnitude of infinity or more. Each part is judged
        /// alone, so a forest is refused even when its total would fit.
        Overflow,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Why `maximum_flow` refused its network. The workspace keeps its previous
    /// result, except after `Panic`.
    pub enum FlowError {
        /// The capacity span does not have one capacity per edge.
        CapacityCount,
        /// A capacity is NaN, negative infinity or negative, even on a self-loop.
        InvalidCapacity,
        /// A terminal is not below the node count.
        UnknownNode,
        /// The source and the sink are one node.
        SameTerminals,
        /// With T the total of the finite capacities of edges that are not
        /// self-loops, 4T is not finite. So the largest `int64_t` total accepted is
        /// 2^61 - 1, even when the flow would be smaller.
        Overflow,
        /// Campion panicked, which is a bug. The workspace's results have no
        /// meaning until its next solve.
        Panic,
    }

    /// The algorithm that a flow workspace's `maximum_flow` runs. All three find the
    /// same value, cuts and `is_cut_unique` on `int64_t`, though the flows may differ.
    pub enum FlowAlgorithm {
        /// Dinic's blocking flows, which the overloads without an algorithm run.
        Dinic,
        /// Push-relabel that takes the node with the highest label first.
        PushRelabel,
        /// Push-relabel that takes nodes first in, first out.
        PushRelabelFifo,
    }

    /// How a solve of a flow workspace ended.
    pub enum FlowStatus {
        /// The workspace holds a maximum flow and its two closest minimum cuts,
        /// which on `double` round as the workspace says.
        Optimal,
        /// Every s-t cut crosses an infinite edge, and the workspace holds a path
        /// of infinite arcs.
        Infeasible,
    }

    /// Why `global_minimum_cut` returned no outcome.
    pub enum CutError {
        /// The weight span does not have one weight per edge.
        WeightCount,
        /// A weight is NaN, negative infinity or negative, even on a self-loop.
        InvalidWeight,
        /// The graph has fewer than two nodes, so it has no cut.
        TooFewNodes,
        /// Let T be the total of the finite weights of edges that are not
        /// self-loops. On a `Graph`, 2T is not finite, so the largest `int64_t`
        /// total accepted is 2^62 - 1. On a `Digraph`, 4T' is not finite, where T'
        /// adds 2T for each infinite edge that is not a self-loop, so with no
        /// infinite edge the largest `int64_t` total accepted is 2^61 - 1. Either
        /// holds even when the cut would be smaller.
        Overflow,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// How a global minimum cut ended.
    pub enum CutStatus {
        /// The outcome holds a global minimum cut, up to rounding on `double`.
        Optimal,
        /// Every cut crosses an infinite edge, and the outcome holds infinite edges
        /// along which every node reaches every other.
        Infeasible,
    }

    /// Why `minimum_cut_tree` returned no tree.
    pub enum CutTreeError {
        /// The weight span does not have one weight per edge.
        WeightCount,
        /// A weight is NaN, infinite or negative, even on a self-loop.
        InvalidWeight,
        /// With T the total of the weights of edges that are not self-loops, 4T is
        /// not finite. So the largest `int64_t` total accepted is 2^61 - 1.
        Overflow,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Why `MatchingWorkspace::maximum_bipartite_matching` refused its sides. The
    /// workspace keeps its previous result, except after `Panic`.
    pub enum SidesError {
        /// `is_right` does not have one flag per node.
        FlagCount,
        /// An edge other than a self-loop has both ends on one side.
        EdgeInsideSide,
        /// Campion panicked, which is a bug. The workspace's results have no
        /// meaning until its next solve.
        Panic,
    }

    /// Why `GeneralMatchingWorkspace::maximum_matching` returned no matching. Every
    /// graph has one, so only a bug can cause this.
    pub enum MatchingError {
        /// Campion panicked, which is a bug. The workspace's results have no
        /// meaning until its next solve.
        Panic,
    }

    /// Why an assignment solve, or a call of an assignment workspace, returned no
    /// result. The sides are checked before the costs. A workspace keeps its previous
    /// result, except after `Panic`.
    pub enum AssignmentError {
        /// The cost span does not have one cost per edge.
        CostCount,
        /// A cost is NaN or negative infinity, even on a self-loop.
        InvalidCost,
        /// `is_right` does not have one flag per node.
        FlagCount,
        /// An edge other than a self-loop has both ends on one side, even if its cost
        /// is infinite.
        EdgeInsideSide,
        /// With r the node count of the smaller side, k 16r rounded up to a power of
        /// two, and M the largest magnitude of a finite cost on an edge that is not a
        /// self-loop, kM is not finite. So the largest `int64_t` magnitude accepted is
        /// 2^59 - 1 when r is 0 or 1, 2^58 - 1 when it is 2 and 2^57 - 1 when it is 3
        /// or 4, and `INT64_MIN` and `-INT64_MAX` are refused, even when the optimum
        /// would fit.
        Overflow,
        /// A dense workspace's rows and columns together number 2^32 or more.
        TooManyNodes,
        /// A workspace's `reoptimise` names a changed node that the instance does not
        /// have.
        UnknownNode,
        /// Campion panicked, which is a bug. A workspace's results have no meaning
        /// until its next solve.
        Panic,
    }

    /// How a minimum assignment ended.
    pub enum AssignmentStatus {
        /// The outcome holds an assignment of least cost, up to rounding on `double`.
        Optimal,
        /// No assignment covers the smaller side, and the outcome holds a Hall
        /// violator.
        Infeasible,
    }

    /// Why a weighted matching refused its input. A workspace keeps its previous
    /// result, except after `Panic`.
    pub enum WeightError {
        /// The weight span does not have one weight per edge.
        WeightCount,
        /// A weight is NaN or negative infinity, even on a self-loop.
        InvalidWeight,
        /// With n the node count, k 16n rounded up to a power of two, and W the
        /// largest magnitude of a finite weight on an edge that is not a self-loop, kW
        /// is not finite. So the largest `int64_t` magnitude accepted is 2^58 - 1 on
        /// two nodes and 2^57 - 1 on three or four, and `INT64_MIN` and `-INT64_MAX`
        /// are refused. `minimum_weight_perfect_matching` applies this before it looks
        /// for a perfect matching.
        Overflow,
        /// The graph has 2^31 nodes or more, because a blossom needs an id that fits in
        /// a `uint32_t`. Rust panics on such a graph, so the bridge refuses it first.
        TooManyNodes,
        /// Campion panicked, which is a bug. A workspace's results have no meaning
        /// until its next solve.
        Panic,
    }

    /// How a minimum weight perfect matching ended.
    pub enum PerfectMatchingStatus {
        /// The outcome holds a perfect matching of least weight, up to rounding on
        /// `double`.
        Optimal,
        /// No matching of the finite edges covers every node, and the outcome holds a
        /// Gallai-Edmonds set that proves it.
        Infeasible,
    }

    /// Why an SCC solve or `condensation` returned no result. Every digraph has
    /// strongly connected components, so only a bug can cause this.
    pub enum SccError {
        /// Campion panicked, which is a bug. A workspace's results have no meaning
        /// until its next solve.
        Panic,
    }

    /// Why `minimum_arborescence` returned no outcome. The checks run in this order.
    pub enum ArborescenceError {
        /// The weight span does not have one weight per edge.
        WeightCount,
        /// A weight is NaN or negative infinity, on any edge.
        InvalidWeight,
        /// The root is not below the node count, which is every root of a digraph
        /// with no nodes.
        UnknownRoot,
        /// An arc is usable when its weight is finite, it is no self-loop and it does
        /// not enter the root. With n the node count, k 16n rounded up to a power of
        /// two, and W the largest magnitude of a usable arc's weight, kW is not
        /// finite. So the largest `int64_t` magnitude accepted is 2^58 - 1 on two
        /// nodes and 2^57 - 1 on three or four, and `INT64_MIN` and `-INT64_MAX` are
        /// refused on a usable arc, even when the arborescence would fit. Unusable
        /// arcs are exempt, so their weights need only be valid.
        Overflow,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// How a minimum arborescence ended.
    pub enum ArborescenceStatus {
        /// The outcome holds a minimum arborescence, up to rounding on `double`.
        Optimal,
        /// The root cannot reach some nodes along usable arcs, and the outcome holds
        /// every such node.
        Infeasible,
    }

    /// An undirected multigraph, which never changes once it is built.
    ///
    /// Edge `i` joins `sources[i]` and `targets[i]`, so edge ids follow input
    /// order. Parallel edges and self-loops are kept.
    #[diplomat::opaque]
    pub struct Graph(pub(crate) campion_graph::Graph);

    impl Graph {
        pub fn create(node_count: u32, sources: &[u32], targets: &[u32]) -> Result<Box<Graph>, GraphError> {
            guarded(GraphError::Panic, || {
                let graph = campion_graph::Graph::from_edges(node_count, sources, targets)?;
                Ok(Box::new(Graph(graph)))
            })
        }

        pub fn node_count(&self) -> u32 {
            self.0.node_count()
        }

        pub fn edge_count(&self) -> u32 {
            self.0.edge_count()
        }
    }

    /// A directed multigraph, which never changes once it is built.
    ///
    /// Edge `i` runs from `sources[i]` to `targets[i]`, so edge ids follow input
    /// order. Parallel edges and self-loops are kept.
    #[diplomat::opaque]
    pub struct Digraph(pub(crate) campion_graph::Digraph);

    impl Digraph {
        pub fn create(node_count: u32, sources: &[u32], targets: &[u32]) -> Result<Box<Digraph>, GraphError> {
            guarded(GraphError::Panic, || {
                let graph = campion_graph::Digraph::from_edges(node_count, sources, targets)?;
                Ok(Box::new(Digraph(graph)))
            })
        }

        pub fn node_count(&self) -> u32 {
            self.0.node_count()
        }

        pub fn edge_count(&self) -> u32 {
            self.0.edge_count()
        }
    }

    /// The buffers of Tarjan's strongly connected components and the last result,
    /// reused between solves. Once it has solved a digraph, a solve of a digraph with
    /// no more nodes allocates nothing, whatever its shape. Before the first solve
    /// every result is empty or zero.
    #[diplomat::opaque_mut]
    pub struct SccWorkspace {
        solver: scc::SccWorkspace,
        labels: Vec<u32>,
        grouped_nodes: Vec<u32>,
        cycle: Vec<u32>,
    }

    impl SccWorkspace {
        pub fn create() -> Box<SccWorkspace> {
            Box::new(SccWorkspace {
                solver: scc::SccWorkspace::new(),
                labels: Vec::new(),
                grouped_nodes: Vec::new(),
                cycle: Vec::new(),
            })
        }

        /// Finds the strongly connected components of `graph` with Tarjan's
        /// algorithm, and a cycle if it has one.
        pub fn solve(&mut self, graph: &Digraph) -> Result<(), SccError> {
            guarded(SccError::Panic, || {
                self.solver.solve(&graph.0);
                // Each buffer holds at most one entry per node, as a cycle repeats
                // no node, so keeping room for that many lets a later solve of no
                // more nodes allocate nothing.
                let nodes = graph.0.node_count() as usize;
                self.labels.clear();
                self.labels.reserve(nodes);
                let labels = self.solver.labels().iter();
                self.labels
                    .extend(labels.map(|label| label.expect("a solve of the whole graph labels every node")));
                copy_nodes(&mut self.grouped_nodes, self.solver.grouped_nodes(), nodes);
                self.cycle.clear();
                self.cycle.reserve(nodes);
                self.cycle
                    .extend(self.solver.cycle().iter().map(|arc| arc.index() as u32));
                Ok(())
            })
        }

        /// The number of components.
        pub fn count(&self) -> u32 {
            self.solver.count()
        }

        /// Per node, its component. Components are numbered from zero so that no
        /// edge runs from a higher number to a lower one.
        pub fn labels<'a>(&'a self) -> &'a [u32] {
            &self.labels
        }

        /// The nodes in order of their component's number.
        pub fn grouped_nodes<'a>(&'a self) -> &'a [u32] {
            &self.grouped_nodes
        }

        /// The forward arcs of a cycle with no repeated node and at least two edges,
        /// in order, or nothing if the only cycles are self-loops. Arc `2e` runs along
        /// edge `e` from its first end to its second.
        pub fn cycle<'a>(&'a self) -> &'a [u32] {
            &self.cycle
        }

        /// The nodes in an order that runs every edge but a self-loop forward, which
        /// is `grouped_nodes`, or nothing if `cycle` is not empty.
        pub fn topological_order<'a>(&'a self) -> &'a [u32] {
            if self.cycle.is_empty() {
                &self.grouped_nodes
            } else {
                &[]
            }
        }
    }

    /// A digraph with each strongly connected component contracted to a node.
    #[diplomat::opaque]
    pub struct Condensation {
        graph: Digraph,
        input_edges: Vec<u32>,
        labels: Vec<u32>,
    }

    impl Condensation {
        /// The contracted digraph. Node `c` is component `c`, so each edge runs from
        /// a lower id to a higher one. Every edge between two components stays, so it
        /// can have parallel edges.
        pub fn graph<'a>(&'a self) -> &'a Digraph {
            &self.graph
        }

        /// Per edge of `graph`, the input edge it stands for, in ascending order.
        pub fn input_edges<'a>(&'a self) -> &'a [u32] {
            &self.input_edges
        }

        /// Per input node, its component, as `SccWorkspace::labels` numbers them.
        pub fn labels<'a>(&'a self) -> &'a [u32] {
            &self.labels
        }
    }

    /// Contracts each strongly connected component of `graph` to a node. A self-loop
    /// and an edge inside a component leave no edge.
    pub fn condensation(graph: &Digraph) -> Result<Box<Condensation>, SccError> {
        guarded(SccError::Panic, || {
            let found = scc::condensation(&graph.0, View::ALL).expect("a view of everything fits any graph");
            let labels = found.labels.iter();
            Ok(Box::new(Condensation {
                graph: Digraph(found.graph),
                input_edges: edge_ids(&found.input_edges),
                labels: labels
                    .map(|label| label.expect("a condensation of the whole graph labels every node"))
                    .collect(),
            }))
        })
    }

    /// Per node, whether it is in the subtree below one edge of a cut tree.
    #[diplomat::opaque]
    pub struct Subtree(Vec<bool>);

    impl Subtree {
        pub fn flags<'a>(&'a self) -> &'a [bool] {
            &self.0
        }
    }

    #[diplomat::macro_rules]
    macro_rules! bind_forest {
        ($cost:ty, $forest:ident, $solve:ident) => {
            /// A minimum spanning forest: its edge ids in ascending order and
            /// their total weight.
            #[diplomat::opaque]
            pub struct $forest {
                edges: Vec<u32>,
                weight: $cost,
            }

            impl $forest {
                pub fn edges<'a>(&'a self) -> &'a [u32] {
                    &self.edges
                }

                pub fn weight(&self) -> $cost {
                    self.weight
                }
            }

            /// Finds the minimum spanning forest of `graph` with Kruskal's
            /// algorithm. `weights` has one weight per edge, indexed by edge id.
            #[diplomat::attr(cpp, rename = "minimum_spanning_forest")]
            pub fn $solve(graph: &Graph, weights: &[$cost]) -> Result<Box<$forest>, ForestError> {
                guarded(ForestError::Panic, || {
                    let forest = spanning::minimum_spanning_forest(&graph.0, weights)?;
                    Ok(Box::new($forest {
                        edges: edge_ids(&forest.edges),
                        weight: forest.weight,
                    }))
                })
            }
        };
    }

    #[diplomat::macro_rules]
    macro_rules! bind_flow {
        ($cost:ty, $workspace:ident) => {
            /// The buffers of Dinic's algorithm and of push-relabel and the last
            /// result, reused between solves. Once each algorithm it runs has warmed
            /// it up, it allocates nothing for a network no larger than one it has
            /// solved.
            ///
            /// After an optimal solve, `infinite_path` is empty. After an infeasible
            /// one, only `infinite_path` has meaning. Before the first solve every
            /// result is empty or zero.
            ///
            /// On `double` the search rounds as Rust's does, so the flow may break
            /// a capacity or conservation by a little, and its value may differ
            /// from its cuts'. The cuts prove the flow maximum only when the
            /// capacities, the flows and their sums are integers below 2^53.
            #[diplomat::opaque_mut]
            pub struct $workspace(FlowSolvers<$cost>);

            impl $workspace {
                pub fn create() -> Box<$workspace> {
                    Box::new($workspace(FlowSolvers::new()))
                }

                /// Finds a maximum flow from `source` to `sink` with Dinic's
                /// algorithm, along each edge from its first end to its second.
                /// `capacities` has one capacity per edge, indexed by edge id.
                #[diplomat::attr(cpp, rename = "maximum_flow")]
                pub fn maximum_flow_directed(
                    &mut self,
                    graph: &Digraph,
                    capacities: &[$cost],
                    source: u32,
                    sink: u32,
                ) -> Result<FlowStatus, FlowError> {
                    self.maximum_flow_directed_with(graph, capacities, source, sink, FlowAlgorithm::Dinic)
                }

                /// Finds a maximum flow as the directed overload does, but each
                /// edge carries flow either way.
                #[diplomat::attr(cpp, rename = "maximum_flow")]
                pub fn maximum_flow_undirected(
                    &mut self,
                    graph: &Graph,
                    capacities: &[$cost],
                    source: u32,
                    sink: u32,
                ) -> Result<FlowStatus, FlowError> {
                    self.maximum_flow_undirected_with(graph, capacities, source, sink, FlowAlgorithm::Dinic)
                }

                /// Finds a maximum flow as the directed overload without an
                /// algorithm does, with `algorithm`.
                #[diplomat::attr(cpp, rename = "maximum_flow")]
                pub fn maximum_flow_directed_with(
                    &mut self,
                    graph: &Digraph,
                    capacities: &[$cost],
                    source: u32,
                    sink: u32,
                    algorithm: FlowAlgorithm,
                ) -> Result<FlowStatus, FlowError> {
                    guarded(FlowError::Panic, || {
                        let (source, sink) = (NodeId::new(source), NodeId::new(sink));
                        let instance = flow::Instance::directed(&graph.0, capacities, source, sink)?;
                        Ok(self.0.maximum_flow(&instance, graph.0.node_count(), algorithm))
                    })
                }

                /// Finds a maximum flow as the undirected overload without an
                /// algorithm does, with `algorithm`.
                #[diplomat::attr(cpp, rename = "maximum_flow")]
                pub fn maximum_flow_undirected_with(
                    &mut self,
                    graph: &Graph,
                    capacities: &[$cost],
                    source: u32,
                    sink: u32,
                    algorithm: FlowAlgorithm,
                ) -> Result<FlowStatus, FlowError> {
                    guarded(FlowError::Panic, || {
                        let (source, sink) = (NodeId::new(source), NodeId::new(sink));
                        let instance = flow::Instance::undirected(&graph.0, capacities, source, sink)?;
                        Ok(self.0.maximum_flow(&instance, graph.0.node_count(), algorithm))
                    })
                }

                /// Per edge, the net flow from its first end to its second, which
                /// on a `Graph` may be negative.
                pub fn flows<'a>(&'a self) -> &'a [$cost] {
                    self.0.flows()
                }

                /// The net flow out of the source, summed in ascending edge id order.
                pub fn value(&self) -> $cost {
                    self.0.value()
                }

                /// Per node, whether it is on the source side of the minimum cut
                /// closest to the source.
                pub fn closest_to_source<'a>(&'a self) -> &'a [bool] {
                    self.0.closest_to_source()
                }

                /// Per node, whether it is on the source side of the minimum cut
                /// closest to the sink.
                pub fn closest_to_sink<'a>(&'a self) -> &'a [bool] {
                    self.0.closest_to_sink()
                }

                /// Whether exactly one set of nodes gives a minimum cut.
                pub fn is_cut_unique(&self) -> bool {
                    self.0.is_cut_unique()
                }

                /// The arc ids of a shortest path of infinite arcs from the source
                /// to the sink. Arc `2e` runs along edge `e` from its first end to
                /// its second, and arc `2e + 1` runs back.
                pub fn infinite_path<'a>(&'a self) -> &'a [u32] {
                    &self.0.path
                }

                /// How many blocking flows Dinic's algorithm pushed, or how many
                /// global relabellings push-relabel ran, in the last solve.
                pub fn phases(&self) -> u32 {
                    self.0.phases()
                }
            }
        };
    }

    #[diplomat::macro_rules]
    macro_rules! bind_cut {
        ($cost:ty, $outcome:ident, $solve:ident, $solve_directed:ident) => {
            /// The outcome of a global minimum cut. After an optimal solve,
            /// `infinite_edges` is empty. After an infeasible one, `side` is empty
            /// and `value` is zero.
            ///
            /// On `double` the cut is minimum only up to rounding. It is a true
            /// minimum, and its value exact, when the weights are integers and T,
            /// as `CutError::Overflow` defines it, is below 2^53.
            #[diplomat::opaque]
            pub struct $outcome {
                status: CutStatus,
                side: Vec<bool>,
                value: $cost,
                infinite_edges: Vec<u32>,
            }

            impl $outcome {
                pub fn status(&self) -> CutStatus {
                    self.status
                }

                /// Per node, whether it is on the side of the cut that the crossing
                /// edges enter. On a `Graph` this is the side that does not hold
                /// node 0.
                pub fn side<'a>(&'a self) -> &'a [bool] {
                    &self.side
                }

                /// The total weight of the edges that cross the cut, summed in
                /// ascending edge id order.
                pub fn value(&self) -> $cost {
                    self.value
                }

                /// Infinite edges, in ascending id order, along which every node
                /// reaches every other, along their forward arcs on a `Digraph`. On a
                /// `Graph` they form a spanning tree.
                pub fn infinite_edges<'a>(&'a self) -> &'a [u32] {
                    &self.infinite_edges
                }

                fn from_rust(outcome: CutOutcome<$cost>) -> Self {
                    match outcome {
                        CutOutcome::Optimal(found) => $outcome {
                            status: CutStatus::Optimal,
                            side: found.side,
                            value: found.value,
                            infinite_edges: Vec::new(),
                        },
                        CutOutcome::Infeasible { edges } => $outcome {
                            status: CutStatus::Infeasible,
                            side: Vec::new(),
                            value: <$cost as Cost>::ZERO,
                            infinite_edges: edge_ids(&edges),
                        },
                    }
                }
            }

            /// Finds a global minimum cut of `graph` with Stoer and Wagner's
            /// algorithm. `weights` has one weight per edge, indexed by edge id.
            #[diplomat::attr(cpp, rename = "global_minimum_cut")]
            pub fn $solve(graph: &Graph, weights: &[$cost]) -> Result<Box<$outcome>, CutError> {
                guarded(CutError::Panic, || {
                    let instance = cut::Instance::new(&graph.0, weights)?;
                    Ok(Box::new($outcome::from_rust(cut::global_minimum_cut(&instance))))
                })
            }

            /// Finds a global minimum cut of `graph` with Hao and Orlin's
            /// algorithm, where a cut's value is the total capacity of the edges
            /// that enter its side. `capacities` has one capacity per edge,
            /// indexed by edge id.
            #[diplomat::attr(cpp, rename = "global_minimum_cut")]
            pub fn $solve_directed(graph: &Digraph, capacities: &[$cost]) -> Result<Box<$outcome>, CutError> {
                guarded(CutError::Panic, || {
                    let network = cut::Network::directed(&graph.0, capacities)?;
                    Ok(Box::new($outcome::from_rust(cut::hao_orlin(&network))))
                })
            }
        };
    }

    #[diplomat::macro_rules]
    macro_rules! bind_cut_tree {
        ($cost:ty, $tree:ident, $solve:ident) => {
            /// A cut tree rooted at node 0. Entry `i` of `children`, `parents` and
            /// `values` is the tree edge above node `i + 1`.
            ///
            /// On `double` its cuts are minimum only up to rounding. They are true
            /// minima, and its values and total exact, when the weights are
            /// integers and 2T, with T as `CutTreeError::Overflow` defines it, is
            /// below 2^53.
            #[diplomat::opaque]
            pub struct $tree {
                tree: cut_tree::CutTree<$cost>,
                children: Vec<u32>,
                parents: Vec<u32>,
                values: Vec<$cost>,
            }

            impl $tree {
                pub fn children<'a>(&'a self) -> &'a [u32] {
                    &self.children
                }

                pub fn parents<'a>(&'a self) -> &'a [u32] {
                    &self.parents
                }

                /// The value of a minimum cut between the ends of each tree edge, up
                /// to rounding on `double`.
                pub fn values<'a>(&'a self) -> &'a [$cost] {
                    &self.values
                }

                /// The sum of `values`, in that order.
                pub fn total(&self) -> $cost {
                    self.tree.total
                }

                /// The value of a minimum cut between `first` and `second`, up to
                /// rounding on `double`, or none if they are one node or the tree
                /// does not hold them both.
                pub fn minimum_cut(&self, first: u32, second: u32) -> Option<$cost> {
                    self.tree.minimum_cut(NodeId::new(first), NodeId::new(second))
                }

                /// The subtree of `child`, which is a minimum cut between it and its
                /// parent, up to rounding on `double`, or none if no tree edge has
                /// that child.
                pub fn side(&self, child: u32) -> Option<Box<Subtree>> {
                    let side = self.tree.side(NodeId::new(child))?;
                    Some(Box::new(Subtree(side)))
                }
            }

            /// Finds a cut tree of `graph` with Gusfield's algorithm. `weights` has
            /// one weight per edge, indexed by edge id.
            #[diplomat::attr(cpp, rename = "minimum_cut_tree")]
            pub fn $solve(graph: &Graph, weights: &[$cost]) -> Result<Box<$tree>, CutTreeError> {
                guarded(CutTreeError::Panic, || {
                    let instance = cut_tree::Instance::new(&graph.0, weights)?;
                    let tree = cut_tree::minimum_cut_tree(&instance);
                    Ok(Box::new($tree {
                        children: tree.edges.iter().map(|edge| edge.child.index() as u32).collect(),
                        parents: tree.edges.iter().map(|edge| edge.parent.index() as u32).collect(),
                        values: tree.edges.iter().map(|edge| edge.value).collect(),
                        tree,
                    }))
                })
            }
        };
    }

    /// The buffers of Hopcroft-Karp and its last result, reused between solves. Once
    /// warmed up, it allocates nothing for a graph with no more nodes and no more
    /// edges than one it has solved. Before the first solve every result is empty or
    /// zero.
    #[diplomat::opaque_mut]
    pub struct MatchingWorkspace {
        solver: matching::MatchingWorkspace,
        /// The last split checked, kept for its buffer, even after a refusal.
        sides: Option<Sides>,
        matching: MatchingArrays,
        cover: Vec<u32>,
    }

    impl MatchingWorkspace {
        pub fn create() -> Box<MatchingWorkspace> {
            Box::new(MatchingWorkspace {
                solver: matching::MatchingWorkspace::new(),
                sides: None,
                matching: MatchingArrays::default(),
                cover: Vec::new(),
            })
        }

        /// Finds a maximum matching of the bipartite `graph` with Hopcroft-Karp.
        /// `is_right` has one flag per node, true for the right side.
        pub fn maximum_bipartite_matching(&mut self, graph: &Graph, is_right: &[bool]) -> Result<(), SidesError> {
            guarded(SidesError::Panic, || {
                match self.sides.as_mut() {
                    Some(sides) => sides.replace(&graph.0, is_right)?,
                    None => self.sides = Some(Sides::new(&graph.0, is_right.to_vec())?),
                }
                let sides = self.sides.as_ref().expect("a split was just checked");
                let solved = self.solver.maximum_bipartite(&graph.0, sides);
                solved.expect("the sides were just checked against this graph");
                self.matching.copy(self.solver.mates(), self.solver.edges());
                // A König cover has as many nodes as the matching has edges.
                copy_nodes(&mut self.cover, self.solver.cover(), is_right.len() / 2);
                Ok(())
            })
        }

        /// Per node, the arc id of its mate, or -1 if it is free. Arc `2e` runs
        /// along edge `e` from its first end to its second, and arc `2e + 1` runs
        /// back.
        pub fn mates<'a>(&'a self) -> &'a [i64] {
            &self.matching.mates
        }

        /// The matched edges, in ascending id order.
        pub fn edges<'a>(&'a self) -> &'a [u32] {
            &self.matching.edges
        }

        /// A König cover, in ascending id order: as many nodes as `edges`, with an end
        /// of every edge other than a self-loop among them, which proves the matching
        /// maximum.
        pub fn cover<'a>(&'a self) -> &'a [u32] {
            &self.cover
        }

        /// How many search phases the last solve ran.
        pub fn phases(&self) -> u32 {
            self.solver.phases()
        }

        /// How many augmenting path searches the last solve ran.
        pub fn searches(&self) -> u64 {
            self.solver.searches()
        }
    }

    /// The buffers of Edmonds' algorithm and its last result, reused between solves.
    /// Once warmed up, it allocates nothing for a graph with no more nodes and no
    /// more edges than one it has solved. Before the first solve every result is
    /// empty or zero.
    #[diplomat::opaque_mut]
    pub struct GeneralMatchingWorkspace {
        solver: matching::GeneralMatchingWorkspace,
        matching: MatchingArrays,
        barrier: Vec<u32>,
    }

    impl GeneralMatchingWorkspace {
        pub fn create() -> Box<GeneralMatchingWorkspace> {
            Box::new(GeneralMatchingWorkspace {
                solver: matching::GeneralMatchingWorkspace::new(),
                matching: MatchingArrays::default(),
                barrier: Vec::new(),
            })
        }

        /// Finds a maximum matching of `graph`, which may be any graph, with
        /// Edmonds' algorithm.
        pub fn maximum_matching(&mut self, graph: &Graph) -> Result<(), MatchingError> {
            guarded(MatchingError::Panic, || {
                self.solver.maximum(&graph.0);
                self.matching.copy(self.solver.mates(), self.solver.edges());
                // Every node of the barrier is matched to a node outside it.
                let capacity = self.matching.mates.len() / 2;
                copy_nodes(&mut self.barrier, self.solver.barrier(), capacity);
                Ok(())
            })
        }

        /// Per node, the arc id of its mate, or -1 if it is free, as
        /// `MatchingWorkspace::mates` describes.
        pub fn mates<'a>(&'a self) -> &'a [i64] {
            &self.matching.mates
        }

        /// The matched edges, in ascending id order.
        pub fn edges<'a>(&'a self) -> &'a [u32] {
            &self.matching.edges
        }

        /// The Gallai-Edmonds set A, in ascending id order: the nodes outside the set
        /// D of nodes that some maximum matching leaves free, with a neighbour in D.
        /// It proves the matching maximum, and it depends only on the graph.
        pub fn barrier<'a>(&'a self) -> &'a [u32] {
            &self.barrier
        }

        /// How many alternating trees the last solve grew.
        pub fn searches(&self) -> u64 {
            self.solver.searches()
        }

        /// How many blossoms the last solve closed.
        pub fn blossoms(&self) -> u64 {
            self.solver.blossoms()
        }
    }

    #[diplomat::macro_rules]
    macro_rules! bind_assignment {
        ($cost:ty, $outcome:ident, $solve:ident) => {
            /// The outcome of a minimum assignment. After an optimal solve, `violator`
            /// is empty. After an infeasible one, only `violator` has meaning.
            ///
            /// On `double` the search rounds as Rust's does, so the assignment is
            /// complete but may not be of least cost. It is, and its cost is exact,
            /// when the costs are integers and kM, with k and M as
            /// `AssignmentError::Overflow` defines them, is below 2^53.
            #[diplomat::opaque]
            pub struct $outcome {
                status: AssignmentStatus,
                edges: Vec<u32>,
                potentials: Vec<$cost>,
                cost: $cost,
                scans: u64,
                violator: Vec<u32>,
            }

            impl $outcome {
                pub fn status(&self) -> AssignmentStatus {
                    self.status
                }

                /// The chosen edges, in ascending id order.
                pub fn edges<'a>(&'a self) -> &'a [u32] {
                    &self.edges
                }

                /// Per node, its potential, which proves the assignment of least cost,
                /// on `double` only as the outcome says.
                pub fn potentials<'a>(&'a self) -> &'a [$cost] {
                    &self.potentials
                }

                /// The total cost of `edges`, summed in ascending id order.
                pub fn cost(&self) -> $cost {
                    self.cost
                }

                /// How many nodes the searches after the initialisation scanned.
                pub fn scans(&self) -> u64 {
                    self.scans
                }

                /// Nodes of the smaller side, in ascending id order, with fewer
                /// neighbours than members.
                pub fn violator<'a>(&'a self) -> &'a [u32] {
                    &self.violator
                }
            }

            /// Finds an assignment of least cost of the bipartite `graph`, which covers
            /// every node of its smaller side, the left one on a tie. `is_right` has one
            /// flag per node, true for the right side, and `costs` has one cost per
            /// edge, indexed by edge id. An infinite cost forbids its edge.
            #[diplomat::attr(cpp, rename = "minimum_assignment")]
            pub fn $solve(graph: &Graph, is_right: &[bool], costs: &[$cost]) -> Result<Box<$outcome>, AssignmentError> {
                guarded(AssignmentError::Panic, || {
                    let sides = Sides::new(&graph.0, is_right.to_vec()).map_err(assignment::AssignmentError::Sides)?;
                    let outcome = match assignment::minimum_assignment(&graph.0, &sides, costs)? {
                        AssignmentOutcome::Optimal(found) => $outcome {
                            status: AssignmentStatus::Optimal,
                            edges: edge_ids(&found.edges),
                            potentials: found.potentials,
                            cost: found.cost,
                            scans: found.scans,
                            violator: Vec::new(),
                        },
                        AssignmentOutcome::Infeasible { violator } => $outcome {
                            status: AssignmentStatus::Infeasible,
                            edges: Vec::new(),
                            potentials: Vec::new(),
                            cost: <$cost as Cost>::ZERO,
                            scans: 0,
                            violator: node_ids(&violator),
                        },
                    };
                    Ok(Box::new(outcome))
                })
            }
        };
    }

    #[diplomat::macro_rules]
    macro_rules! bind_weighted_matching {
        ($cost:ty, $duals:ident, $workspace:ident, $outcome:ident, $solve:ident) => {
            /// The duals of a weighted matching. Blossom `i` holds the nodes
            /// `blossom_nodes()[blossom_offsets()[i]]` up to, but not including,
            /// `blossom_nodes()[blossom_offsets()[i + 1]]`, those of the blossoms
            /// inside it included.
            #[diplomat::opaque]
            pub struct $duals(FlatDuals<$cost>);

            impl $duals {
                /// Per node, twice its dual, so that half-integer duals of integer
                /// weights stay exact.
                pub fn doubled_nodes<'a>(&'a self) -> &'a [$cost] {
                    &self.0.doubled_nodes
                }

                pub fn blossom_nodes<'a>(&'a self) -> &'a [u32] {
                    &self.0.blossom_nodes
                }

                /// One offset per blossom and one more, starting with 0.
                pub fn blossom_offsets<'a>(&'a self) -> &'a [usize] {
                    &self.0.blossom_offsets
                }

                /// Per blossom, its dual, which is not doubled.
                pub fn blossom_duals<'a>(&'a self) -> &'a [$cost] {
                    &self.0.blossom_duals
                }
            }

            /// The buffers of the weighted blossom and its last result, reused
            /// between solves. Once a solve of the same kind has warmed it up, a solve
            /// allocates nothing for a graph with no more nodes and no more edges than
            /// one it has solved. Before the first solve every result is empty or zero.
            ///
            /// An infinite weight makes its edge absent, and a self-loop is inert. On
            /// `double` the solve rounds as Rust's does, so the matching is valid but
            /// can fall short of the optimum, in weight or in size. It is optimal, and
            /// its weight exact, when the weights are integers and kW, with k and W as
            /// `WeightError::Overflow` defines them, is below 2^53.
            #[diplomat::opaque_mut]
            pub struct $workspace {
                solver: matching::WeightedMatchingWorkspace<$cost>,
                matching: MatchingArrays,
                barrier: Vec<u32>,
            }

            impl $workspace {
                pub fn create() -> Box<$workspace> {
                    Box::new($workspace {
                        solver: matching::WeightedMatchingWorkspace::new(),
                        matching: MatchingArrays::default(),
                        barrier: Vec::new(),
                    })
                }

                /// Finds a matching of greatest weight, of any size. `weights` has one
                /// weight per edge, indexed by edge id, and may be negative.
                pub fn maximum_weight_matching(&mut self, graph: &Graph, weights: &[$cost]) -> Result<(), WeightError> {
                    guarded(WeightError::Panic, || {
                        confirm_blossom_ids(&graph.0)?;
                        self.solver.maximum_weight(&graph.0, weights)?;
                        copy_weighted(&self.solver, &mut self.matching, &mut self.barrier);
                        Ok(())
                    })
                }

                /// Finds a heaviest matching among those with the most finite edges,
                /// as `maximum_weight_matching` takes its weights.
                pub fn maximum_cardinality_matching(
                    &mut self,
                    graph: &Graph,
                    weights: &[$cost],
                ) -> Result<(), WeightError> {
                    guarded(WeightError::Panic, || {
                        confirm_blossom_ids(&graph.0)?;
                        self.solver.maximum_cardinality(&graph.0, weights)?;
                        copy_weighted(&self.solver, &mut self.matching, &mut self.barrier);
                        Ok(())
                    })
                }

                /// Per node, the arc id of its mate, or -1 if it is free, as
                /// `MatchingWorkspace::mates` describes.
                pub fn mates<'a>(&'a self) -> &'a [i64] {
                    &self.matching.mates
                }

                /// The matched edges, in ascending id order.
                pub fn edges<'a>(&'a self) -> &'a [u32] {
                    &self.matching.edges
                }

                /// The total weight of `edges`, summed in ascending id order.
                pub fn weight(&self) -> $cost {
                    self.solver.weight()
                }

                /// The Gallai-Edmonds set of the finite edges, in ascending id order,
                /// which proves that no matching of them is larger. It is empty after
                /// `maximum_weight_matching`.
                pub fn barrier<'a>(&'a self) -> &'a [u32] {
                    &self.barrier
                }

                /// The duals of the last solve, which with the barrier prove the
                /// matching optimal, on `double` only when the weights, the duals and
                /// their sums are integers below 2^53. This allocates, and a solve does
                /// not.
                pub fn duals(&self) -> Box<$duals> {
                    Box::new($duals(self.solver.duals().into()))
                }

                /// How many stages the last solve ran.
                pub fn stages(&self) -> u64 {
                    self.solver.stages()
                }

                /// How many blossoms the last solve closed.
                pub fn blossoms(&self) -> u64 {
                    self.solver.blossoms()
                }
            }

            /// The outcome of a minimum weight perfect matching. After an optimal
            /// solve, `barrier` is empty. After an infeasible one, only `barrier` has
            /// meaning.
            ///
            /// The status is exact on `double` too, because it counts nodes, and an
            /// optimal matching is always perfect. On `double` its weight can fall
            /// short of the least, as the workspace says, and where rounding left the
            /// solve short of perfect, its duals need not prove the matching.
            #[diplomat::opaque]
            pub struct $outcome {
                status: PerfectMatchingStatus,
                mates: Vec<i64>,
                edges: Vec<u32>,
                weight: $cost,
                duals: FlatDuals<$cost>,
                barrier: Vec<u32>,
            }

            impl $outcome {
                pub fn status(&self) -> PerfectMatchingStatus {
                    self.status
                }

                /// Per node, the arc id of its mate, as `MatchingWorkspace::mates`
                /// describes.
                pub fn mates<'a>(&'a self) -> &'a [i64] {
                    &self.mates
                }

                /// The matched edges, in ascending id order.
                pub fn edges<'a>(&'a self) -> &'a [u32] {
                    &self.edges
                }

                /// The total weight of `edges`, summed in ascending id order.
                pub fn weight(&self) -> $cost {
                    self.weight
                }

                /// Duals of the negated weights, which prove the matching a lightest
                /// perfect one, on `double` only as the outcome says.
                pub fn duals(&self) -> Box<$duals> {
                    Box::new($duals(self.duals.clone()))
                }

                /// The Gallai-Edmonds set of the finite edges, in ascending id order.
                pub fn barrier<'a>(&'a self) -> &'a [u32] {
                    &self.barrier
                }
            }

            /// Finds a perfect matching of least weight of `graph`, or proves that none
            /// exists. `weights` has one weight per edge, indexed by edge id, and may be
            /// negative. An infinite weight makes its edge absent.
            #[diplomat::attr(cpp, rename = "minimum_weight_perfect_matching")]
            pub fn $solve(graph: &Graph, weights: &[$cost]) -> Result<Box<$outcome>, WeightError> {
                guarded(WeightError::Panic, || {
                    confirm_blossom_ids(&graph.0)?;
                    let outcome = match matching::minimum_weight_perfect_matching(&graph.0, weights)? {
                        PerfectMatchingOutcome::Optimal(found) => $outcome {
                            status: PerfectMatchingStatus::Optimal,
                            mates: found.mates.iter().map(mate_id).collect(),
                            edges: edge_ids(&found.edges),
                            weight: found.weight,
                            duals: found.duals.into(),
                            barrier: Vec::new(),
                        },
                        PerfectMatchingOutcome::Infeasible { barrier } => $outcome {
                            status: PerfectMatchingStatus::Infeasible,
                            mates: Vec::new(),
                            edges: Vec::new(),
                            weight: <$cost as Cost>::ZERO,
                            duals: FlatDuals::empty(),
                            barrier: node_ids(&barrier),
                        },
                    };
                    Ok(Box::new(outcome))
                })
            }
        };
    }

    #[diplomat::macro_rules]
    macro_rules! bind_arborescence {
        ($cost:ty, $outcome:ident, $solve:ident) => {
            /// The outcome of a minimum arborescence. After an optimal solve,
            /// `unreachable` is empty. After an infeasible one, only `unreachable` has
            /// meaning.
            ///
            /// The duals give set `i` the value `dual_values()[i]` and the parent
            /// `dual_parents()[i]`, or -1 for none. Set `i` is node `i` alone for `i`
            /// below the node count, and a contracted set after that, which holds the
            /// sets that name it as their parent and comes after them.
            ///
            /// On `double` the search rounds as Rust's does, so the arborescence can be
            /// slightly heavier than the lightest. It is minimum, its weight exact and
            /// its duals a proof, when the weights are integers and 4nW, with n and W
            /// as `ArborescenceError::Overflow` defines them, is below 2^53. The status
            /// and `unreachable` are exact on `double` too.
            #[diplomat::opaque]
            pub struct $outcome {
                status: ArborescenceStatus,
                edges: Vec<u32>,
                weight: $cost,
                dual_parents: Vec<i64>,
                dual_values: Vec<$cost>,
                unreachable: Vec<u32>,
            }

            impl $outcome {
                pub fn status(&self) -> ArborescenceStatus {
                    self.status
                }

                /// The chosen edges, in ascending id order.
                pub fn edges<'a>(&'a self) -> &'a [u32] {
                    &self.edges
                }

                /// The total weight of `edges`, summed in ascending id order.
                pub fn weight(&self) -> $cost {
                    self.weight
                }

                /// Per set of the duals, the position of the contracted set that holds
                /// it, or -1 for none.
                pub fn dual_parents<'a>(&'a self) -> &'a [i64] {
                    &self.dual_parents
                }

                /// Per set of the duals, its value: zero on the root, of any sign on
                /// another single node, and never negative on a contracted set.
                pub fn dual_values<'a>(&'a self) -> &'a [$cost] {
                    &self.dual_values
                }

                /// Every node that the root cannot reach along usable arcs, in
                /// ascending id order.
                pub fn unreachable<'a>(&'a self) -> &'a [u32] {
                    &self.unreachable
                }
            }

            /// Finds a minimum arborescence of `graph` from `root` with Tarjan's form of
            /// the algorithm of Chu and Liu, Edmonds and Bock. `weights` has one weight
            /// per edge, indexed by edge id, of any sign. An infinite weight makes its
            /// arc absent.
            #[diplomat::attr(cpp, rename = "minimum_arborescence")]
            pub fn $solve(graph: &Digraph, weights: &[$cost], root: u32) -> Result<Box<$outcome>, ArborescenceError> {
                guarded(ArborescenceError::Panic, || {
                    let instance = arborescence::Instance::new(&graph.0, weights, NodeId::new(root))?;
                    let outcome = match arborescence::minimum_arborescence(&instance) {
                        ArborescenceOutcome::Optimal(found) => {
                            let sets = found.duals.sets;
                            $outcome {
                                status: ArborescenceStatus::Optimal,
                                edges: edge_ids(&found.edges),
                                weight: found.weight,
                                dual_parents: sets
                                    .iter()
                                    .map(|set| set.parent.map_or(-1, |parent| parent as i64))
                                    .collect(),
                                dual_values: sets.iter().map(|set| set.value).collect(),
                                unreachable: Vec::new(),
                            }
                        }
                        ArborescenceOutcome::Infeasible { unreachable } => $outcome {
                            status: ArborescenceStatus::Infeasible,
                            edges: Vec::new(),
                            weight: <$cost as Cost>::ZERO,
                            dual_parents: Vec::new(),
                            dual_values: Vec::new(),
                            unreachable: node_ids(&unreachable),
                        },
                    };
                    Ok(Box::new(outcome))
                })
            }
        };
    }

    bind_forest!(i64, Int64Forest, minimum_spanning_forest_int64);
    bind_forest!(f64, Float64Forest, minimum_spanning_forest_float64);
    bind_flow!(i64, Int64FlowWorkspace);
    bind_flow!(f64, Float64FlowWorkspace);
    bind_cut!(
        i64,
        Int64CutOutcome,
        global_minimum_cut_int64,
        directed_global_minimum_cut_int64
    );
    bind_cut!(
        f64,
        Float64CutOutcome,
        global_minimum_cut_float64,
        directed_global_minimum_cut_float64
    );
    bind_cut_tree!(i64, Int64CutTree, minimum_cut_tree_int64);
    bind_cut_tree!(f64, Float64CutTree, minimum_cut_tree_float64);
    bind_assignment!(i64, Int64AssignmentOutcome, minimum_assignment_int64);
    bind_assignment!(f64, Float64AssignmentOutcome, minimum_assignment_float64);
    bind_weighted_matching!(
        i64,
        Int64Duals,
        Int64WeightedMatchingWorkspace,
        Int64PerfectMatchingOutcome,
        minimum_weight_perfect_matching_int64
    );
    bind_weighted_matching!(
        f64,
        Float64Duals,
        Float64WeightedMatchingWorkspace,
        Float64PerfectMatchingOutcome,
        minimum_weight_perfect_matching_float64
    );
    bind_arborescence!(i64, Int64ArborescenceOutcome, minimum_arborescence_int64);
    bind_arborescence!(f64, Float64ArborescenceOutcome, minimum_arborescence_float64);
}

#[cfg(test)]
mod tests {
    use super::fits_blossom_ids;

    #[test]
    fn the_weighted_blossom_refuses_two_to_the_31_nodes() {
        // A graph of 2^31 nodes is too large to build in a test, so this checks the
        // bound that `confirm_blossom_ids` applies.
        assert!(fits_blossom_ids((1 << 31) - 1));
        assert!(!fits_blossom_ids(1 << 31));
    }
}
