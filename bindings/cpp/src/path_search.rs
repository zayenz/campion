//! The `campion::path_search` part of the bridge.
//!
//! Every solve takes the opaque `Digraph` or `Graph` of `campion::graph`. Node and edge
//! ids cross as `uint32_t` values, and a parent edge as an `int64_t` id, with -1 for
//! none, as Python gives it. Each cost type has its own result types, and each solve is
//! overloaded on the weight span. The contraction hierarchy takes `int64_t` weights only,
//! as in Rust.
//!
//! Every result is the one Rust computes, by the same arithmetic in the same order, so it
//! matches Rust's exactly for both cost types. On `i64` it is exact. On `f64` it rounds
//! as Rust's does: a distance is then the least sum along a path in the arithmetic of
//! `f64`, and the pages say when it equals the exact distance. Bellman-Ford and the
//! all-pairs solves return a result only once it passes Rust's check in that arithmetic,
//! and `Rounding` otherwise.
//!
//! The minimum mean and minimum ratio cycle solves take a `Digraph` with `int64_t` weights,
//! and times, only, as in Rust, and give their exact value as a numerator and a
//! denominator.
//!
//! A*, bidirectional Dijkstra and Yen's algorithm take `int64_t` weights only, as in Rust,
//! on either kind of graph.

use campion_core::Cost;
use campion_graph::{Digraph, EdgeId, NodeId};
use campion_path_search::all_pairs::{self, AllPairsError};
use campion_path_search::astar::AStarError;
use campion_path_search::bellman_ford::{self, Rounding};
use campion_path_search::bidirectional::BidirectionalError;
use campion_path_search::contraction_hierarchy::{HierarchyError, UnknownNode};
use campion_path_search::dag_paths;
use campion_path_search::dijkstra::NegativeWeight;
use campion_path_search::min_mean_cycle::{self, MinMeanCycleOutcome};
use campion_path_search::min_ratio_cycle::{self, MinRatioCycleOutcome, RatioError};
use campion_path_search::single_source::{self, Cycle, Instance, NegativeCycle};
use campion_path_search::yen::{self, YenError};

impl From<single_source::PathError> for ffi::PathError {
    fn from(error: single_source::PathError) -> Self {
        use single_source::PathError as Refusal;

        match error {
            Refusal::WeightCount { .. } => Self::WeightCount,
            Refusal::InvalidWeight { .. } | Refusal::VectorWeights => Self::InvalidWeight,
            Refusal::UnknownSource { .. } => Self::UnknownSource,
            Refusal::Overflow => Self::Overflow,
        }
    }
}

impl From<NegativeWeight> for ffi::PathError {
    fn from(_: NegativeWeight) -> Self {
        Self::NegativeWeight
    }
}

impl From<Rounding> for ffi::PathError {
    fn from(_: Rounding) -> Self {
        Self::Rounding
    }
}

impl From<AllPairsError> for ffi::PathError {
    fn from(error: AllPairsError) -> Self {
        match error {
            AllPairsError::TooLarge { .. } => Self::TooLarge,
            AllPairsError::Rounding => Self::Rounding,
        }
    }
}

impl From<HierarchyError> for ffi::PathError {
    fn from(error: HierarchyError) -> Self {
        match error {
            HierarchyError::Path(error) => error.into(),
            HierarchyError::NegativeWeight(error) => error.into(),
            HierarchyError::TooManyArcs => Self::TooManyArcs,
        }
    }
}

impl From<RatioError> for ffi::PathError {
    fn from(error: RatioError) -> Self {
        match error {
            RatioError::Path(error) => error.into(),
            RatioError::TimeCount { .. } => Self::TimeCount,
            RatioError::NegativeTime { .. } => Self::NegativeTime,
            RatioError::ZeroTimeCycle(_) => Self::ZeroTimeCycle,
        }
    }
}

impl From<UnknownNode> for ffi::PathError {
    fn from(_: UnknownNode) -> Self {
        Self::UnknownNode
    }
}

impl From<AStarError> for ffi::PathError {
    fn from(error: AStarError) -> Self {
        match error {
            AStarError::NegativeWeight(error) => error.into(),
            AStarError::UnknownTarget { .. } => Self::UnknownTarget,
            AStarError::HeuristicCount { .. } => Self::HeuristicCount,
            AStarError::HeuristicOutOfRange { .. } => Self::HeuristicOutOfRange,
            AStarError::InconsistentHeuristic { .. } => Self::InconsistentHeuristic,
        }
    }
}

impl From<BidirectionalError> for ffi::PathError {
    fn from(error: BidirectionalError) -> Self {
        match error {
            BidirectionalError::NegativeWeight(error) => error.into(),
            BidirectionalError::UnknownTarget { .. } => Self::UnknownTarget,
        }
    }
}

impl From<YenError> for ffi::PathError {
    fn from(error: YenError) -> Self {
        match error {
            YenError::NegativeWeight(error) => error.into(),
            YenError::UnknownTarget { .. } => Self::UnknownTarget,
        }
    }
}

/// Returns a parent edge as the `int64_t` id C++ reads, or -1 for none.
fn parent_id(parent: &Option<EdgeId>) -> i64 {
    parent.map_or(-1, |edge| edge.index() as i64)
}

/// Copies `parents` into `buffer`, whose room a later copy of no more parents reuses.
fn copy_parents(buffer: &mut Vec<i64>, parents: &[Option<EdgeId>]) {
    buffer.clear();
    buffer.extend(parents.iter().map(parent_id));
}

/// Copies the edges of a path between two nodes into `buffer`, keeping room for a simple
/// path on `node_count` nodes, so that a later copy for no more nodes allocates nothing.
fn copy_path(buffer: &mut Vec<u32>, path: &[EdgeId], node_count: u32) {
    // A simple path has fewer edges than the graph has nodes.
    buffer.clear();
    buffer.reserve(node_count as usize);
    buffer.extend(path.iter().map(|edge| edge.index() as u32));
}

/// Returns whether a query between two nodes reached its target, given its distance.
fn query_status(distance: Option<i64>) -> ffi::QueryStatus {
    match distance {
        Some(_) => ffi::QueryStatus::Reached,
        None => ffi::QueryStatus::Unreachable,
    }
}

/// The simple paths of Yen's algorithm, flattened into arrays. Path `i` has the length
/// `lengths[i]` and the edges `edges[offsets[i]..offsets[i + 1]]`.
struct FlatPaths {
    lengths: Vec<i64>,
    edges: Vec<u32>,
    offsets: Vec<usize>,
}

impl From<Vec<yen::SimplePath>> for FlatPaths {
    fn from(paths: Vec<yen::SimplePath>) -> Self {
        let mut flat = Self {
            lengths: Vec::with_capacity(paths.len()),
            edges: Vec::new(),
            offsets: vec![0],
        };
        for path in paths {
            flat.lengths.push(path.length);
            flat.edges.extend(path.edges.iter().map(|edge| edge.index() as u32));
            flat.offsets.push(flat.edges.len());
        }
        flat
    }
}

// Diplomat refuses a bridge function named as a module that the bridge imports, so the
// bridge's `yen` calls this.
fn solve_yen(instance: &Instance<'_, i64>, target: u32, k: usize) -> Result<FlatPaths, ffi::PathError> {
    Ok(yen::shortest_simple_paths(instance, NodeId::new(target), k)?.into())
}

/// A cost type whose longest paths cross the bridge.
trait LengthCost: Cost + Copy {
    /// The length of a node that no longest path reaches, which is below every length.
    const UNREACHED: Self;
}

impl LengthCost for i64 {
    const UNREACHED: Self = -<i64 as Cost>::INFINITY;
}

impl LengthCost for f64 {
    const UNREACHED: Self = f64::NEG_INFINITY;
}

/// The outcome of a solve that gives paths or a cycle: a value and a parent per node, or
/// per pair of nodes, after `Optimal`, and the cycle after `NegativeCycle` or `Cycle`.
struct PathsOutcome<C> {
    status: ffi::PathStatus,
    values: Vec<C>,
    parents: Vec<i64>,
    cycle_start: u32,
    cycle_edges: Vec<u32>,
}

impl<C> PathsOutcome<C> {
    fn optimal(values: Vec<C>, parents: &[Option<EdgeId>]) -> Self {
        Self {
            status: ffi::PathStatus::Optimal,
            values,
            parents: parents.iter().map(parent_id).collect(),
            cycle_start: 0,
            cycle_edges: Vec::new(),
        }
    }

    fn with_cycle(status: ffi::PathStatus, start: NodeId, edges: &[EdgeId]) -> Self {
        Self {
            status,
            values: Vec::new(),
            parents: Vec::new(),
            cycle_start: start.index() as u32,
            cycle_edges: edges.iter().map(|edge| edge.index() as u32).collect(),
        }
    }

    fn negative_cycle(cycle: &NegativeCycle) -> Self {
        Self::with_cycle(ffi::PathStatus::NegativeCycle, cycle.start, &cycle.edges)
    }

    fn cycle(cycle: &Cycle) -> Self {
        Self::with_cycle(ffi::PathStatus::Cycle, cycle.start, &cycle.edges)
    }
}

fn solve_bellman_ford<C: Cost + Copy>(instance: &Instance<'_, C>) -> Result<PathsOutcome<C>, ffi::PathError> {
    Ok(match bellman_ford::shortest_paths(instance)? {
        bellman_ford::ShortestPathsOutcome::Optimal(paths) => PathsOutcome::optimal(paths.distances, &paths.parents),
        bellman_ford::ShortestPathsOutcome::Infeasible { cycle } => PathsOutcome::negative_cycle(&cycle),
    })
}

fn solve_dag_shortest<C: Cost + Copy>(instance: &Instance<'_, C>) -> PathsOutcome<C> {
    match dag_paths::shortest_paths(instance) {
        Ok(paths) => PathsOutcome::optimal(paths.distances, &paths.parents),
        Err(cycle) => PathsOutcome::cycle(&cycle),
    }
}

fn solve_dag_longest<C: LengthCost>(instance: &Instance<'_, C>) -> PathsOutcome<C> {
    match dag_paths::longest_paths(instance) {
        Ok(paths) => {
            let lengths = paths.lengths.iter().map(|length| length.unwrap_or(C::UNREACHED));
            PathsOutcome::optimal(lengths.collect(), &paths.parents)
        }
        Err(cycle) => PathsOutcome::cycle(&cycle),
    }
}

/// An all-pairs solver of the crate, Floyd-Warshall or Johnson.
type AllPairsSolver<C> = fn(&all_pairs::Instance<'_, C>) -> Result<all_pairs::ShortestPathsOutcome<C>, AllPairsError>;

fn solve_all_pairs<C: Cost + Copy>(
    instance: &all_pairs::Instance<'_, C>,
    solve: AllPairsSolver<C>,
) -> Result<PathsOutcome<C>, ffi::PathError> {
    Ok(match solve(instance)? {
        all_pairs::ShortestPathsOutcome::Optimal(paths) => PathsOutcome::optimal(paths.distances, &paths.parents),
        all_pairs::ShortestPathsOutcome::Infeasible { cycle } => PathsOutcome::negative_cycle(&cycle),
    })
}

/// The outcome of a cycle solve: after `Optimal`, a cycle whose value is `weight` over
/// `denominator`, with the potentials that prove it least, and after `Infeasible`, a
/// topological order of the digraph.
struct CycleOutcome {
    status: ffi::CycleStatus,
    weight: i64,
    denominator: i64,
    cycle_start: u32,
    cycle_edges: Vec<u32>,
    potentials: Vec<i64>,
    order: Vec<u32>,
}

impl CycleOutcome {
    fn optimal(weight: i64, denominator: i64, cycle: &Cycle, potentials: Vec<i64>) -> Self {
        Self {
            status: ffi::CycleStatus::Optimal,
            weight,
            denominator,
            cycle_start: cycle.start.index() as u32,
            cycle_edges: cycle.edges.iter().map(|edge| edge.index() as u32).collect(),
            potentials,
            order: Vec::new(),
        }
    }

    fn infeasible(order: &[NodeId]) -> Self {
        Self {
            status: ffi::CycleStatus::Infeasible,
            weight: 0,
            denominator: 0,
            cycle_start: 0,
            cycle_edges: Vec::new(),
            potentials: Vec::new(),
            order: order.iter().map(|node| node.index() as u32).collect(),
        }
    }
}

// The cycle solves build their own instances because Diplomat refuses a bridge function
// named as a module that the bridge imports.
fn solve_min_mean_cycle(graph: &Digraph, weights: &[i64]) -> Result<CycleOutcome, ffi::PathError> {
    let instance = min_mean_cycle::Instance::new(graph, weights)?;
    Ok(match min_mean_cycle::solve(&instance) {
        MinMeanCycleOutcome::Optimal(found) => CycleOutcome::optimal(
            found.mean.weight(),
            i64::from(found.mean.arcs()),
            &found.cycle,
            found.potentials,
        ),
        MinMeanCycleOutcome::Infeasible { order } => CycleOutcome::infeasible(&order),
    })
}

fn solve_min_ratio_cycle(graph: &Digraph, weights: &[i64], times: &[i64]) -> Result<CycleOutcome, ffi::PathError> {
    let instance = min_ratio_cycle::Instance::new(graph, weights, times)?;
    Ok(match min_ratio_cycle::solve(&instance) {
        MinRatioCycleOutcome::Optimal(found) => {
            CycleOutcome::optimal(found.ratio.weight(), found.ratio.time(), &found.cycle, found.potentials)
        }
        MinRatioCycleOutcome::Infeasible { order } => CycleOutcome::infeasible(&order),
    })
}

#[diplomat::bridge]
#[allow(
    clippy::needless_lifetimes,
    reason = "Diplomat requires named lifetimes on borrowed returns"
)]
#[diplomat::abi_rename = "campion_path_search_{0}"]
#[diplomat::attr(auto, namespace = "path_search")]
pub mod ffi {
    use campion_core::Cost;
    use campion_graph::NodeId;
    use campion_path_search::single_source::Instance;
    use campion_path_search::{
        all_pairs, astar, bidirectional, contraction_hierarchy, dijkstra, floyd_warshall, johnson,
    };

    use super::{
        CycleOutcome, FlatPaths, PathsOutcome, copy_parents, copy_path, query_status, solve_all_pairs,
        solve_bellman_ford, solve_dag_longest, solve_dag_shortest, solve_min_mean_cycle, solve_min_ratio_cycle,
        solve_yen,
    };
    use crate::graph::ffi::{Digraph, Graph};
    use crate::guarded;

    /// Why a path solve, a hierarchy build or a query refused its input. A workspace
    /// keeps its previous result, except after `Panic`.
    pub enum PathError {
        /// The weight span does not have one weight per edge.
        WeightCount,
        /// A `double` weight is NaN or negative infinity.
        InvalidWeight,
        /// The source is not below the node count.
        UnknownSource,
        /// A weight is negative, which Dijkstra's algorithm, the contraction hierarchy, A*,
        /// bidirectional Dijkstra and Yen's algorithm refuse. On `double`, -0.0 is not
        /// negative.
        NegativeWeight,
        /// With n the node count, k 4n rounded up to a power of two, and W the largest
        /// magnitude of a finite weight, kW is not finite. So the largest `int64_t`
        /// magnitude accepted is 2^61 - 1 on one node, 2^60 - 1 on two and 2^59 - 1 on
        /// three or four, even when every distance would fit. The all-pairs solves also
        /// ask k²W to be finite, so on three or four nodes they accept 2^55 - 1. The cycle
        /// solves scale W further, as their pages say.
        Overflow,
        /// The all-pairs matrices of n × n entries do not fit in memory.
        TooLarge,
        /// Rounding on `double` gave Bellman-Ford or an all-pairs solve a result that fails
        /// its check. That cannot happen on `int64_t`.
        Rounding,
        /// The contraction hierarchy would need more than 2^32 - 1 arcs.
        TooManyArcs,
        /// A query's source or target is not below the hierarchy's node count.
        UnknownNode,
        /// The target of A*, bidirectional Dijkstra or Yen's algorithm is not below the
        /// node count.
        UnknownTarget,
        /// The A* heuristic does not have one value per node.
        HeuristicCount,
        /// An A* heuristic value is negative or above 2^62 - 1.
        HeuristicOutOfRange,
        /// The A* heuristic is not consistent: on some edge of finite weight w from u to
        /// v, either way on a `Graph`, `h[u] > w + h[v]`.
        InconsistentHeuristic,
        /// The time span of a ratio cycle solve does not have one time per edge.
        TimeCount,
        /// A ratio cycle solve was given a negative time.
        NegativeTime,
        /// A cycle of edges of finite weight takes zero total time, so it has no ratio.
        ZeroTimeCycle,
        /// Campion panicked, which is a bug. A workspace's results have no meaning until
        /// its next solve.
        Panic,
    }

    /// How a solve that gives paths or a cycle ended.
    pub enum PathStatus {
        /// The outcome holds the paths, which are shortest, or longest, up to rounding
        /// on `double`.
        Optimal,
        /// The source reaches a cycle of negative total weight, or, for an all-pairs
        /// solve, the graph has one, and the outcome holds it. Only Bellman-Ford and the
        /// all-pairs solves end so.
        NegativeCycle,
        /// The edges of finite weight close a cycle, so the graph has no topological
        /// order, and the outcome holds that cycle. Only the DAG solves end so.
        Cycle,
    }

    /// How a minimum mean or minimum ratio cycle solve ended.
    pub enum CycleStatus {
        /// The outcome holds a cycle of least value and the potentials that prove it.
        Optimal,
        /// The digraph has no cycle of edges of finite weight, and the outcome holds a
        /// topological order that shows it.
        Infeasible,
    }

    /// A cycle of least mean, or a topological order. After `Optimal`, the mean is
    /// `weight` over `arcs`, the cycle's own weight and number of edges, and `order` is
    /// empty. After `Infeasible`, only `order` has meaning.
    #[diplomat::opaque]
    pub struct MeanCycleOutcome(CycleOutcome);

    impl MeanCycleOutcome {
        pub fn status(&self) -> CycleStatus {
            self.0.status
        }

        /// The total weight of the cycle.
        pub fn weight(&self) -> i64 {
            self.0.weight
        }

        /// The number of edges of the cycle.
        pub fn arcs(&self) -> u32 {
            u32::try_from(self.0.denominator).expect("a cycle has fewer edges than 2^32")
        }

        /// A node on the cycle.
        pub fn cycle_start(&self) -> u32 {
            self.0.cycle_start
        }

        /// The edges of the cycle in order, from `cycle_start` back to it.
        pub fn cycle_edges<'a>(&'a self) -> &'a [u32] {
            &self.0.cycle_edges
        }

        /// A potential d per node: every edge from u to v of finite weight w has
        /// `d[v] <= d[u] + arcs * w - weight`, so no cycle has a lower mean.
        pub fn potentials<'a>(&'a self) -> &'a [i64] {
            &self.0.potentials
        }

        /// Every node once, with every edge of finite weight from an earlier node to a
        /// later one.
        pub fn order<'a>(&'a self) -> &'a [u32] {
            &self.0.order
        }
    }

    /// A cycle of least ratio, or a topological order. After `Optimal`, the ratio is
    /// `weight` over `time`, the cycle's own totals, and `order` is empty. After
    /// `Infeasible`, only `order` has meaning.
    #[diplomat::opaque]
    pub struct RatioCycleOutcome(CycleOutcome);

    impl RatioCycleOutcome {
        pub fn status(&self) -> CycleStatus {
            self.0.status
        }

        /// The total weight of the cycle.
        pub fn weight(&self) -> i64 {
            self.0.weight
        }

        /// The total time of the cycle, which is positive.
        pub fn time(&self) -> i64 {
            self.0.denominator
        }

        /// A node on the cycle.
        pub fn cycle_start(&self) -> u32 {
            self.0.cycle_start
        }

        /// The edges of the cycle in order, from `cycle_start` back to it.
        pub fn cycle_edges<'a>(&'a self) -> &'a [u32] {
            &self.0.cycle_edges
        }

        /// A potential d per node: every edge from u to v of finite weight w and time t
        /// has `d[v] <= d[u] + time * w - weight * t`, so no cycle has a lower ratio.
        pub fn potentials<'a>(&'a self) -> &'a [i64] {
            &self.0.potentials
        }

        /// Every node once, with every edge of finite weight from an earlier node to a
        /// later one.
        pub fn order<'a>(&'a self) -> &'a [u32] {
            &self.0.order
        }
    }

    /// Finds a cycle of least mean weight per edge with Howard's policy iteration, or a
    /// topological order if the digraph has no cycle. `weights` has one weight per edge,
    /// indexed by edge id, of any sign. `campion::graph::INF` makes its edge absent.
    pub fn min_mean_cycle(graph: &Digraph, weights: &[i64]) -> Result<Box<MeanCycleOutcome>, PathError> {
        guarded(PathError::Panic, || {
            Ok(Box::new(MeanCycleOutcome(solve_min_mean_cycle(&graph.0, weights)?)))
        })
    }

    /// Finds a cycle of least total weight over total time with Howard's policy iteration,
    /// or a topological order if the digraph has no cycle. `weights` is as for
    /// `min_mean_cycle`, and `times` has one time per edge, none of them negative, so that
    /// every cycle takes positive total time.
    pub fn min_ratio_cycle(
        graph: &Digraph,
        weights: &[i64],
        times: &[i64],
    ) -> Result<Box<RatioCycleOutcome>, PathError> {
        guarded(PathError::Panic, || {
            Ok(Box::new(RatioCycleOutcome(solve_min_ratio_cycle(
                &graph.0, weights, times,
            )?)))
        })
    }

    /// How a query of a contraction hierarchy ended.
    pub enum QueryStatus {
        /// The source reaches the target, and the workspace holds a shortest path.
        Reached,
        /// The source cannot reach the target.
        Unreachable,
    }

    /// A digraph preprocessed once for fast shortest-path queries between two nodes, which
    /// never changes once it is built. Changing a weight means building it again.
    #[diplomat::opaque]
    pub struct ContractionHierarchy(contraction_hierarchy::ContractionHierarchy);

    impl ContractionHierarchy {
        /// Builds the hierarchy of `graph`. `weights` has one weight per edge, indexed by
        /// edge id, none of them negative. `campion::graph::INF` makes its edge absent.
        pub fn create(graph: &Digraph, weights: &[i64]) -> Result<Box<ContractionHierarchy>, PathError> {
            guarded(PathError::Panic, || {
                let hierarchy = contraction_hierarchy::ContractionHierarchy::build(&graph.0, weights)?;
                Ok(Box::new(ContractionHierarchy(hierarchy)))
            })
        }

        pub fn node_count(&self) -> u32 {
            self.0.node_count()
        }

        /// How many arcs the preprocessing added to stand for paths of two arcs.
        pub fn shortcut_count(&self) -> usize {
            self.0.shortcut_count()
        }
    }

    /// The buffers of a hierarchy query and its last answer, reused between queries. Once
    /// it has answered a query on a hierarchy, a query on that hierarchy, or on one with no
    /// more nodes and no more arcs, allocates nothing. Before the first query, `distance`
    /// is `campion::graph::INF` and `path` is empty.
    ///
    /// A hierarchy never changes, so several workspaces may query one hierarchy at once.
    #[diplomat::opaque_mut]
    pub struct QueryWorkspace {
        solver: contraction_hierarchy::QueryWorkspace,
        path: Vec<u32>,
    }

    impl QueryWorkspace {
        pub fn create() -> Box<QueryWorkspace> {
            Box::new(QueryWorkspace {
                solver: contraction_hierarchy::QueryWorkspace::new(),
                path: Vec::new(),
            })
        }

        /// Finds a shortest path from `source` to `target` in `hierarchy` by a
        /// bidirectional search, and replaces the previous answer with it.
        pub fn query(
            &mut self,
            hierarchy: &ContractionHierarchy,
            source: u32,
            target: u32,
        ) -> Result<QueryStatus, PathError> {
            guarded(PathError::Panic, || {
                self.solver
                    .query(&hierarchy.0, NodeId::new(source), NodeId::new(target))?;
                copy_path(&mut self.path, self.solver.path(), hierarchy.0.node_count());
                Ok(query_status(self.solver.distance()))
            })
        }

        /// The distance of the last answer, or `campion::graph::INF` if its target is
        /// unreachable.
        pub fn distance(&self) -> i64 {
            self.solver.distance().unwrap_or(<i64 as Cost>::INFINITY)
        }

        /// The edges of the last answer's path, from the source to the target: a simple
        /// path whose weights add up to `distance`. It is empty if the target is
        /// unreachable or is the source.
        pub fn path<'a>(&'a self) -> &'a [u32] {
            &self.path
        }
    }

    /// The buffers of an A* query and its last answer, reused between queries. Once it has
    /// answered a query, a query with no more nodes and no more arcs to search allocates
    /// nothing. A directed edge gives one arc to search and an undirected edge two. Before
    /// the first query, `distance` is `campion::graph::INF` and `path` is empty.
    #[diplomat::opaque_mut]
    pub struct AStarWorkspace {
        solver: astar::AStarWorkspace,
        path: Vec<u32>,
    }

    impl AStarWorkspace {
        pub fn create() -> Box<AStarWorkspace> {
            Box::new(AStarWorkspace {
                solver: astar::AStarWorkspace::new(),
                path: Vec::new(),
            })
        }

        /// Finds a shortest path from `source` to `target` by A* search, along each edge
        /// from its first end to its second, and replaces the previous answer with it.
        /// `weights` has one weight per edge, indexed by edge id, none of them negative.
        /// `heuristic` has one estimate per node of its distance to `target`, from 0 to
        /// 2^62 - 1, and must be consistent: `h[u] <= w + h[v]` for every edge of finite
        /// weight w from u to v. Zero everywhere is consistent.
        #[diplomat::attr(cpp, rename = "query")]
        pub fn query_directed(
            &mut self,
            graph: &Digraph,
            weights: &[i64],
            source: u32,
            target: u32,
            heuristic: &[i64],
        ) -> Result<QueryStatus, PathError> {
            guarded(PathError::Panic, || {
                let instance = Instance::directed(&graph.0, weights, NodeId::new(source))?;
                self.answer(&instance, target, heuristic, graph.0.node_count())
            })
        }

        /// Finds a shortest path as the directed overload does, but along each edge either
        /// way, so the heuristic must be consistent both ways.
        #[diplomat::attr(cpp, rename = "query")]
        pub fn query_undirected(
            &mut self,
            graph: &Graph,
            weights: &[i64],
            source: u32,
            target: u32,
            heuristic: &[i64],
        ) -> Result<QueryStatus, PathError> {
            guarded(PathError::Panic, || {
                let instance = Instance::undirected(&graph.0, weights, NodeId::new(source))?;
                self.answer(&instance, target, heuristic, graph.0.node_count())
            })
        }

        /// The distance of the last answer, or `campion::graph::INF` if its target is
        /// unreachable.
        pub fn distance(&self) -> i64 {
            self.solver.distance().unwrap_or(<i64 as Cost>::INFINITY)
        }

        /// The edges of the last answer's path, from the source to the target: a simple
        /// path whose weights add up to `distance`. It is empty if the target is
        /// unreachable or is the source.
        pub fn path<'a>(&'a self) -> &'a [u32] {
            &self.path
        }

        /// Answers the query and copies its path, keeping room for one on `node_count`
        /// nodes.
        fn answer(
            &mut self,
            instance: &Instance<'_, i64>,
            target: u32,
            heuristic: &[i64],
            node_count: u32,
        ) -> Result<QueryStatus, PathError> {
            self.solver.query(instance, NodeId::new(target), heuristic)?;
            copy_path(&mut self.path, self.solver.path(), node_count);
            Ok(query_status(self.solver.distance()))
        }
    }

    /// The buffers of a bidirectional Dijkstra query and its last answer, reused between
    /// queries, as an `AStarWorkspace` reuses its own.
    #[diplomat::opaque_mut]
    pub struct BidirectionalWorkspace {
        solver: bidirectional::BidirectionalWorkspace,
        path: Vec<u32>,
    }

    impl BidirectionalWorkspace {
        pub fn create() -> Box<BidirectionalWorkspace> {
            Box::new(BidirectionalWorkspace {
                solver: bidirectional::BidirectionalWorkspace::new(),
                path: Vec::new(),
            })
        }

        /// Finds a shortest path from `source` to `target` by bidirectional Dijkstra, along
        /// each edge from its first end to its second, and replaces the previous answer
        /// with it. `weights` has one weight per edge, indexed by edge id, none of them
        /// negative. Of several shortest paths, the one it gives can differ from A*'s.
        #[diplomat::attr(cpp, rename = "query")]
        pub fn query_directed(
            &mut self,
            graph: &Digraph,
            weights: &[i64],
            source: u32,
            target: u32,
        ) -> Result<QueryStatus, PathError> {
            guarded(PathError::Panic, || {
                let instance = Instance::directed(&graph.0, weights, NodeId::new(source))?;
                self.answer(&instance, target, graph.0.node_count())
            })
        }

        /// Finds a shortest path as the directed overload does, but along each edge either
        /// way.
        #[diplomat::attr(cpp, rename = "query")]
        pub fn query_undirected(
            &mut self,
            graph: &Graph,
            weights: &[i64],
            source: u32,
            target: u32,
        ) -> Result<QueryStatus, PathError> {
            guarded(PathError::Panic, || {
                let instance = Instance::undirected(&graph.0, weights, NodeId::new(source))?;
                self.answer(&instance, target, graph.0.node_count())
            })
        }

        /// The distance of the last answer, or `campion::graph::INF` if its target is
        /// unreachable.
        pub fn distance(&self) -> i64 {
            self.solver.distance().unwrap_or(<i64 as Cost>::INFINITY)
        }

        /// The edges of the last answer's path, from the source to the target: a simple
        /// path whose weights add up to `distance`. It is empty if the target is
        /// unreachable or is the source.
        pub fn path<'a>(&'a self) -> &'a [u32] {
            &self.path
        }

        /// Answers the query and copies its path, keeping room for one on `node_count`
        /// nodes.
        fn answer(
            &mut self,
            instance: &Instance<'_, i64>,
            target: u32,
            node_count: u32,
        ) -> Result<QueryStatus, PathError> {
            self.solver.query(instance, NodeId::new(target))?;
            copy_path(&mut self.path, self.solver.path(), node_count);
            Ok(query_status(self.solver.distance()))
        }
    }

    /// The simple paths that Yen's algorithm found, by length, then by the fewest edges,
    /// then by their edge ids in path order. Path `i` has the length `lengths()[i]` and the
    /// edges `edges()[offsets()[i]]` up to, but not including, `edges()[offsets()[i + 1]]`,
    /// from the source to the target.
    #[diplomat::opaque]
    pub struct SimplePaths(FlatPaths);

    impl SimplePaths {
        /// Per path, the sum of the weights of its edges.
        pub fn lengths<'a>(&'a self) -> &'a [i64] {
            &self.0.lengths
        }

        pub fn edges<'a>(&'a self) -> &'a [u32] {
            &self.0.edges
        }

        /// One offset per path and one more, starting with 0.
        pub fn offsets<'a>(&'a self) -> &'a [usize] {
            &self.0.offsets
        }
    }

    /// Finds the first `k` simple paths from `source` to `target` with Yen's algorithm,
    /// along each edge from its first end to its second, or all of them if there are
    /// fewer. `weights` has one weight per edge, indexed by edge id, none of them negative.
    /// A simple path visits no node twice, and parallel edges give different paths. A
    /// `target` that `source` cannot reach gives no path, and `target` equal to `source`
    /// the one path with no edge.
    #[diplomat::attr(cpp, rename = "yen")]
    pub fn yen_directed(
        graph: &Digraph,
        weights: &[i64],
        source: u32,
        target: u32,
        k: usize,
    ) -> Result<Box<SimplePaths>, PathError> {
        guarded(PathError::Panic, || {
            let instance = Instance::directed(&graph.0, weights, NodeId::new(source))?;
            Ok(Box::new(SimplePaths(solve_yen(&instance, target, k)?)))
        })
    }

    /// Finds the simple paths as the directed overload does, but along each edge either
    /// way.
    #[diplomat::attr(cpp, rename = "yen")]
    pub fn yen_undirected(
        graph: &Graph,
        weights: &[i64],
        source: u32,
        target: u32,
        k: usize,
    ) -> Result<Box<SimplePaths>, PathError> {
        guarded(PathError::Panic, || {
            let instance = Instance::undirected(&graph.0, weights, NodeId::new(source))?;
            Ok(Box::new(SimplePaths(solve_yen(&instance, target, k)?)))
        })
    }

    #[diplomat::macro_rules]
    macro_rules! bind_dijkstra {
        ($cost:ty, $workspace:ident) => {
            /// The buffers of Dijkstra's algorithm and its last result, reused between
            /// solves. Once it has solved an instance, a solve with no more nodes and no
            /// more arcs to search allocates nothing, whatever the weights. A directed edge
            /// gives one arc to search and an undirected edge two. Before the first solve
            /// every result is empty.
            ///
            /// On `double` each distance is the least sum along a path in the arithmetic of
            /// `double`. It is the exact distance when the weights are integers and
            /// (n - 1)W, with W the largest finite weight, is at most 2^53.
            #[diplomat::opaque_mut]
            pub struct $workspace {
                solver: dijkstra::DijkstraWorkspace<$cost>,
                parents: Vec<i64>,
            }

            impl $workspace {
                pub fn create() -> Box<$workspace> {
                    Box::new($workspace {
                        solver: dijkstra::DijkstraWorkspace::new(),
                        parents: Vec::new(),
                    })
                }

                /// Finds the shortest paths from `source` to every node with Dijkstra's
                /// algorithm, along each edge from its first end to its second. `weights`
                /// has one weight per edge, indexed by edge id, none of them negative.
                #[diplomat::attr(cpp, rename = "shortest_paths")]
                pub fn shortest_paths_directed(
                    &mut self,
                    graph: &Digraph,
                    weights: &[$cost],
                    source: u32,
                ) -> Result<(), PathError> {
                    guarded(PathError::Panic, || {
                        let instance = Instance::directed(&graph.0, weights, NodeId::new(source))?;
                        self.solver.solve(&instance)?;
                        copy_parents(&mut self.parents, self.solver.parents());
                        Ok(())
                    })
                }

                /// Finds the shortest paths as the directed overload does, but along each
                /// edge either way.
                #[diplomat::attr(cpp, rename = "shortest_paths")]
                pub fn shortest_paths_undirected(
                    &mut self,
                    graph: &Graph,
                    weights: &[$cost],
                    source: u32,
                ) -> Result<(), PathError> {
                    guarded(PathError::Panic, || {
                        let instance = Instance::undirected(&graph.0, weights, NodeId::new(source))?;
                        self.solver.solve(&instance)?;
                        copy_parents(&mut self.parents, self.solver.parents());
                        Ok(())
                    })
                }

                /// Per node, its distance from the source, or the infinite weight if the
                /// source cannot reach it.
                pub fn distances<'a>(&'a self) -> &'a [$cost] {
                    self.solver.distances()
                }

                /// Per node, the edge by which a shortest path enters it, or -1 for the
                /// source and for a node the source cannot reach.
                pub fn parents<'a>(&'a self) -> &'a [i64] {
                    &self.parents
                }
            }
        };
    }

    #[diplomat::macro_rules]
    macro_rules! bind_outcomes {
        ($cost:ty, $shortest:ident, $longest:ident, $all_pairs:ident) => {
            /// The shortest paths from a source, or a cycle. After `Optimal`,
            /// `cycle_edges` is empty and `cycle_start` zero. After a cycle, only
            /// `cycle_start` and `cycle_edges` have meaning.
            #[diplomat::opaque]
            pub struct $shortest(PathsOutcome<$cost>);

            impl $shortest {
                pub fn status(&self) -> PathStatus {
                    self.0.status
                }

                /// Per node, its distance from the source, or the infinite weight if the
                /// source cannot reach it.
                pub fn distances<'a>(&'a self) -> &'a [$cost] {
                    &self.0.values
                }

                /// Per node, the edge by which a shortest path enters it, or -1 for the
                /// source and for a node the source cannot reach.
                pub fn parents<'a>(&'a self) -> &'a [i64] {
                    &self.0.parents
                }

                /// A node on the cycle.
                pub fn cycle_start(&self) -> u32 {
                    self.0.cycle_start
                }

                /// The edges of the cycle in order, from `cycle_start` back to it.
                pub fn cycle_edges<'a>(&'a self) -> &'a [u32] {
                    &self.0.cycle_edges
                }
            }

            /// The longest paths from a source in a graph with no cycle, or a cycle, as
            /// the shortest-paths outcome holds them.
            #[diplomat::opaque]
            pub struct $longest(PathsOutcome<$cost>);

            impl $longest {
                pub fn status(&self) -> PathStatus {
                    self.0.status
                }

                /// Per node, the length of a longest path from the source, or the
                /// negated infinite weight if the source cannot reach it:
                /// `-campion::graph::INF` in `int64_t`, and negative infinity in `double`.
                pub fn lengths<'a>(&'a self) -> &'a [$cost] {
                    &self.0.values
                }

                /// Per node, the edge by which a longest path enters it, or -1 for the
                /// source and for a node the source cannot reach.
                pub fn parents<'a>(&'a self) -> &'a [i64] {
                    &self.0.parents
                }

                /// A node on the cycle.
                pub fn cycle_start(&self) -> u32 {
                    self.0.cycle_start
                }

                /// The edges of the cycle in order, from `cycle_start` back to it.
                pub fn cycle_edges<'a>(&'a self) -> &'a [u32] {
                    &self.0.cycle_edges
                }
            }

            /// The shortest paths between every pair of nodes, or a negative cycle. With n
            /// the node count, entry `s * n + t` of `distances` and `parents` is for the
            /// path from `s` to `t`. After `NegativeCycle`, only `cycle_start` and
            /// `cycle_edges` have meaning.
            #[diplomat::opaque]
            pub struct $all_pairs(PathsOutcome<$cost>);

            impl $all_pairs {
                pub fn status(&self) -> PathStatus {
                    self.0.status
                }

                /// The n × n distances, row by row, with the infinite weight where `s`
                /// cannot reach `t`.
                pub fn distances<'a>(&'a self) -> &'a [$cost] {
                    &self.0.values
                }

                /// The n × n parents, row by row: the edge by which a shortest path from
                /// `s` enters `t`, or -1 where `t` is `s` or `s` cannot reach it.
                pub fn parents<'a>(&'a self) -> &'a [i64] {
                    &self.0.parents
                }

                /// A node on the negative cycle.
                pub fn cycle_start(&self) -> u32 {
                    self.0.cycle_start
                }

                /// The edges of the negative cycle in order, from `cycle_start` back to it.
                pub fn cycle_edges<'a>(&'a self) -> &'a [u32] {
                    &self.0.cycle_edges
                }
            }
        };
    }

    #[diplomat::macro_rules]
    macro_rules! bind_bellman_ford {
        ($cost:ty, $shortest:ident, $directed:ident, $undirected:ident) => {
            /// Finds the shortest paths from `source` to every node with the Bellman-Ford
            /// algorithm, along each edge from its first end to its second, or a cycle of
            /// negative total weight that the source reaches. `weights` has one weight per
            /// edge, indexed by edge id, of any sign.
            #[diplomat::attr(cpp, rename = "bellman_ford")]
            pub fn $directed(graph: &Digraph, weights: &[$cost], source: u32) -> Result<Box<$shortest>, PathError> {
                guarded(PathError::Panic, || {
                    let instance = Instance::directed(&graph.0, weights, NodeId::new(source))?;
                    Ok(Box::new($shortest(solve_bellman_ford(&instance)?)))
                })
            }

            /// Finds the shortest paths as the directed overload does, but along each edge
            /// either way, so a negative edge is a negative cycle.
            #[diplomat::attr(cpp, rename = "bellman_ford")]
            pub fn $undirected(graph: &Graph, weights: &[$cost], source: u32) -> Result<Box<$shortest>, PathError> {
                guarded(PathError::Panic, || {
                    let instance = Instance::undirected(&graph.0, weights, NodeId::new(source))?;
                    Ok(Box::new($shortest(solve_bellman_ford(&instance)?)))
                })
            }
        };
    }

    #[diplomat::macro_rules]
    macro_rules! bind_dag_paths {
        (
            $cost:ty,
            $shortest:ident,
            $longest:ident,
            $shortest_directed:ident,
            $shortest_undirected:ident,
            $longest_directed:ident,
            $longest_undirected:ident
        ) => {
            /// Finds the shortest paths from `source` to every node in topological order,
            /// along each edge from its first end to its second, or a cycle of edges of
            /// finite weight. `weights` has one weight per edge, indexed by edge id, of any
            /// sign.
            #[diplomat::attr(cpp, rename = "dag_shortest_paths")]
            pub fn $shortest_directed(
                graph: &Digraph,
                weights: &[$cost],
                source: u32,
            ) -> Result<Box<$shortest>, PathError> {
                guarded(PathError::Panic, || {
                    let instance = Instance::directed(&graph.0, weights, NodeId::new(source))?;
                    Ok(Box::new($shortest(solve_dag_shortest(&instance))))
                })
            }

            /// Finds the shortest paths as the directed overload does, but along each edge
            /// either way, so only a graph whose weights are all infinite has no cycle.
            #[diplomat::attr(cpp, rename = "dag_shortest_paths")]
            pub fn $shortest_undirected(
                graph: &Graph,
                weights: &[$cost],
                source: u32,
            ) -> Result<Box<$shortest>, PathError> {
                guarded(PathError::Panic, || {
                    let instance = Instance::undirected(&graph.0, weights, NodeId::new(source))?;
                    Ok(Box::new($shortest(solve_dag_shortest(&instance))))
                })
            }

            /// Finds the longest paths from `source` to every node in topological order, as
            /// `dag_shortest_paths` takes its input.
            #[diplomat::attr(cpp, rename = "dag_longest_paths")]
            pub fn $longest_directed(
                graph: &Digraph,
                weights: &[$cost],
                source: u32,
            ) -> Result<Box<$longest>, PathError> {
                guarded(PathError::Panic, || {
                    let instance = Instance::directed(&graph.0, weights, NodeId::new(source))?;
                    Ok(Box::new($longest(solve_dag_longest(&instance))))
                })
            }

            /// Finds the longest paths as the directed overload does, but along each edge
            /// either way.
            #[diplomat::attr(cpp, rename = "dag_longest_paths")]
            pub fn $longest_undirected(
                graph: &Graph,
                weights: &[$cost],
                source: u32,
            ) -> Result<Box<$longest>, PathError> {
                guarded(PathError::Panic, || {
                    let instance = Instance::undirected(&graph.0, weights, NodeId::new(source))?;
                    Ok(Box::new($longest(solve_dag_longest(&instance))))
                })
            }
        };
    }

    #[diplomat::macro_rules]
    macro_rules! bind_all_pairs {
        (
            $cost:ty,
            $all_pairs:ident,
            $floyd_warshall_directed:ident,
            $floyd_warshall_undirected:ident,
            $johnson_directed:ident,
            $johnson_undirected:ident
        ) => {
            /// Finds the shortest paths between every pair of nodes with the
            /// Floyd-Warshall algorithm, along each edge from its first end to its second,
            /// or a cycle of negative total weight. `weights` has one weight per edge,
            /// indexed by edge id, of any sign. It suits dense graphs.
            #[diplomat::attr(cpp, rename = "floyd_warshall")]
            pub fn $floyd_warshall_directed(graph: &Digraph, weights: &[$cost]) -> Result<Box<$all_pairs>, PathError> {
                guarded(PathError::Panic, || {
                    let instance = all_pairs::Instance::directed(&graph.0, weights)?;
                    let outcome = solve_all_pairs(&instance, floyd_warshall::shortest_paths)?;
                    Ok(Box::new($all_pairs(outcome)))
                })
            }

            /// Finds the shortest paths as the directed overload does, but along each edge
            /// either way, so a negative edge is a negative cycle.
            #[diplomat::attr(cpp, rename = "floyd_warshall")]
            pub fn $floyd_warshall_undirected(graph: &Graph, weights: &[$cost]) -> Result<Box<$all_pairs>, PathError> {
                guarded(PathError::Panic, || {
                    let instance = all_pairs::Instance::undirected(&graph.0, weights)?;
                    let outcome = solve_all_pairs(&instance, floyd_warshall::shortest_paths)?;
                    Ok(Box::new($all_pairs(outcome)))
                })
            }

            /// Finds the shortest paths between every pair of nodes with Johnson's
            /// algorithm, as `floyd_warshall` takes its input. It suits sparse graphs.
            #[diplomat::attr(cpp, rename = "johnson")]
            pub fn $johnson_directed(graph: &Digraph, weights: &[$cost]) -> Result<Box<$all_pairs>, PathError> {
                guarded(PathError::Panic, || {
                    let instance = all_pairs::Instance::directed(&graph.0, weights)?;
                    let outcome = solve_all_pairs(&instance, johnson::shortest_paths)?;
                    Ok(Box::new($all_pairs(outcome)))
                })
            }

            /// Finds the shortest paths as the directed overload does, but along each edge
            /// either way.
            #[diplomat::attr(cpp, rename = "johnson")]
            pub fn $johnson_undirected(graph: &Graph, weights: &[$cost]) -> Result<Box<$all_pairs>, PathError> {
                guarded(PathError::Panic, || {
                    let instance = all_pairs::Instance::undirected(&graph.0, weights)?;
                    let outcome = solve_all_pairs(&instance, johnson::shortest_paths)?;
                    Ok(Box::new($all_pairs(outcome)))
                })
            }
        };
    }

    bind_dijkstra!(i64, Int64DijkstraWorkspace);
    bind_dijkstra!(f64, Float64DijkstraWorkspace);
    bind_outcomes!(
        i64,
        Int64ShortestPathsOutcome,
        Int64LongestPathsOutcome,
        Int64AllPairsOutcome
    );
    bind_outcomes!(
        f64,
        Float64ShortestPathsOutcome,
        Float64LongestPathsOutcome,
        Float64AllPairsOutcome
    );
    bind_bellman_ford!(
        i64,
        Int64ShortestPathsOutcome,
        bellman_ford_directed_int64,
        bellman_ford_undirected_int64
    );
    bind_bellman_ford!(
        f64,
        Float64ShortestPathsOutcome,
        bellman_ford_directed_float64,
        bellman_ford_undirected_float64
    );
    bind_dag_paths!(
        i64,
        Int64ShortestPathsOutcome,
        Int64LongestPathsOutcome,
        dag_shortest_paths_directed_int64,
        dag_shortest_paths_undirected_int64,
        dag_longest_paths_directed_int64,
        dag_longest_paths_undirected_int64
    );
    bind_dag_paths!(
        f64,
        Float64ShortestPathsOutcome,
        Float64LongestPathsOutcome,
        dag_shortest_paths_directed_float64,
        dag_shortest_paths_undirected_float64,
        dag_longest_paths_directed_float64,
        dag_longest_paths_undirected_float64
    );
    bind_all_pairs!(
        i64,
        Int64AllPairsOutcome,
        floyd_warshall_directed_int64,
        floyd_warshall_undirected_int64,
        johnson_directed_int64,
        johnson_undirected_int64
    );
    bind_all_pairs!(
        f64,
        Float64AllPairsOutcome,
        floyd_warshall_directed_float64,
        floyd_warshall_undirected_float64,
        johnson_directed_float64,
        johnson_undirected_float64
    );
}
