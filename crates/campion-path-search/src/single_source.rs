//! The single-source path problems that [`dijkstra`](crate::dijkstra),
//! [`bellman_ford`](crate::bellman_ford) and [`dag_paths`](crate::dag_paths) solve: their
//! instance, their results, the range rule and the checks that confirm a result without
//! trusting the algorithm. The same instance checks an answer between two nodes, which
//! [`astar`](crate::astar) and [`bidirectional`](crate::bidirectional) give with its
//! evidence, as [Point-to-point answers](self#point-to-point-answers) describes.
//!
//! [`Instance::directed`] and [`Instance::undirected`] take a graph, a weight per
//! [`EdgeId`] and a source. Any [`Cost`] type serves:
//!
//! ```
//! use campion_graph::{Digraph, NodeId};
//! use campion_path_search::bellman_ford::{ShortestPathsOutcome, shortest_paths};
//! use campion_path_search::single_source::Instance;
//!
//! // The arc into node 2 is negative, so the way through node 1 is shorter.
//! let graph = Digraph::from_edges(3, &[0, 0, 1], &[2, 1, 2])?;
//! let weights = [1_i64, 4, -5];
//! let instance = Instance::directed(&graph, &weights, NodeId::new(0))?;
//!
//! let ShortestPathsOutcome::Optimal(paths) = shortest_paths(&instance)? else {
//!     panic!("the graph has no cycle");
//! };
//! assert_eq!(paths.distances, [0, 4, -1]);
//! assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! An edge of a [`Graph`] can be used in either direction, and an edge of a [`Digraph`]
//! from its source to its target only.
//!
//! - An infinite weight makes its edge absent, as everywhere in this crate. NaN and
//!   negative infinity are refused as [`PathError::InvalidWeight`].
//! - An instance accepts negative weights, which Bellman-Ford handles and Dijkstra
//!   refuses. An undirected edge of negative weight is a negative cycle, there and back.
//! - A node that the source cannot reach has an infinite distance and no parent.
//! - Parallel edges are kept, each with its own id. A self-loop of negative weight is a
//!   negative cycle, and any other self-loop can never shorten a path.
//!
//! The distances are the certificate: as potentials, they make every usable arc between
//! nodes at finite distances of non-negative reduced weight. A source that reaches a
//! cycle of negative total weight has no shortest paths, and a [`NegativeCycle`] is then
//! the certificate.
//!
//! # Range
//!
//! This rule requires scalar costs. A lexicographic bound cannot bound the
//! lower priorities of partial paths or of walks around a negative cycle.
//! Both single-source and all-pairs instances refuse vector weights with
//! [`PathError::VectorWeights`].
//!
//! [`Cost::plus`] saturates, so [`Instance::directed`] and [`Instance::undirected`]
//! refuse weights that could reach the end of the range, as [`PathError::Overflow`]. Let
//! W be the largest magnitude of a finite weight of any edge, self-loops and edges the
//! source cannot reach included, or zero if no weight is finite. Let k be 4n rounded up
//! to a power of two, and L = kW / 2. Then kW must stay finite: on `i64` below
//! `i64::MAX`, which is its infinity, and on `f64` at most `f64::MAX`. So with three
//! nodes, k is 16 and the largest `i64` magnitude accepted is 2⁵⁹ − 1, for a weight of
//! either sign. On `f64`, `f64::MAX / 16.0` is accepted and the next value up is refused.
//! Then −kW is above the lowest value of either type too, so the rule covers negative
//! sums.
//!
//! That rule keeps every sum of a solve, a check and the oracle finite:
//!
//! 1. A sum of at most n weights, added from zero, has a magnitude of at most nW. On
//!    `f64`, rounding each time, it is at most nW(1 + u)ⁿ with u = 2⁻⁵³, which is below
//!    2nW because n is below 2³². And 2nW ≤ L.
//! 2. Without a negative cycle, a shortest distance is the sum along a simple path, so
//!    its magnitude is below L.
//! 3. Dijkstra adds a weight to a distance, which gives at most L + W ≤ kW.
//! 4. Bellman-Ford keeps every distance within L of zero, and so its sums within kW.
//!    Distances only fall, and a node first gets a finite distance by one arc from a node
//!    that had one before it. So the i-th node to get one has a distance of at most a sum
//!    of i weights, below L. It stops as soon as a distance would fall below −L, which
//!    shows a negative cycle, as [its documentation](crate::bellman_ford#negative-cycles)
//!    explains.
//! 5. A check refuses a finite claimed distance whose magnitude is above L, and a cycle
//!    of more than n edges. Every value it adds a weight to is then at most L in
//!    magnitude, and a cycle's sum is below 2nW.
//!
//! The factor 4 rather than 2 is what keeps the bound on `f64` rigorous, and one rule
//! serves both types. For weights that are not negative, W is the largest weight.
//!
//! [`min_mean_cycle`](crate::min_mean_cycle#range) extends this rule to the weights it
//! scales by a cycle's length: it applies the rule with 2nW in place of W.
//! [`min_ratio_cycle`](crate::min_ratio_cycle#range) applies it with 4n²WT² in place of W,
//! for the largest transit time T.
//!
//! The sum of the distances, which [`distance_sum`] gives, can reach about n²W / 2 in
//! magnitude, which this rule does not bound. So it is checked after a solve rather than
//! refused on entry, and [`distance_sum`] returns `None` if it overflows.
//!
//! # `f64`
//!
//! On `i64` every sum is exact, so every result and every check below holds as stated.
//! On `f64` each addition rounds, and what holds is weaker.
//!
//! A solve adds the weights of a path from the source in path order, rounding each time.
//! On `f64` a returned distance is exactly the least such sum over all paths from the
//! source, so the result is optimal in the arithmetic it uses. That value can differ from
//! the exact real distance by rounding. There is no tolerance and no clamp. The rounding
//! is monotone, which is what makes this work: a larger partial sum never rounds to a
//! smaller total. So the induction along a path in [Checking](self#checking) holds in the
//! arithmetic of `f64`.
//!
//! Rounding can decide whether a cycle is negative, though, and in either direction:
//!
//! - It can hide a negative cycle. With arcs (0, 1, 10¹⁶) and (1, 1, −1), the distances
//!   0 and 10¹⁶ pass [`Instance::check_shortest_paths`], because 10¹⁶ − 1 rounds to 10¹⁶,
//!   and the self-loop of weight −1 passes [`Instance::check_negative_cycle`] as well.
//! - A cycle can sum below zero along the parents of a search but not from zero in cycle
//!   order, or the other way round. [`bellman_ford`](crate::bellman_ford#rounding)
//!   checks its result before it returns it and reports such a case as
//!   [`Rounding`](crate::bellman_ford::Rounding).
//!
//! So on `f64` the proofs that the source reaches no negative cycle, or that a cycle is
//! negative, hold in the arithmetic of `f64` only.
//!
//! On `f64` with integer weights and kW at most 2⁵³, every sum that a solve, the oracle,
//! or a check of integer distances computes is an integer of at most that magnitude. Each
//! is then exact, so everything said for `i64` holds, and Bellman-Ford never returns
//! `Rounding`. That excludes [`distance_sum`], which adds up to n distances and has its
//! own condition.
//!
//! # Checking
//!
//! [`Instance::check_shortest_paths`] confirms distances and parents from the input alone.
//! It walks the edges rather than a search's adjacency, and shares nothing with a search
//! but the rule that an infinite weight makes its edge absent. It requires, in this
//! order:
//!
//! 1. A distance and a parent per node.
//! 2. Every distance infinite, or finite and at most L in magnitude.
//! 3. The source at distance zero, with no parent.
//! 4. Feasible potentials: no usable arc from a node at a finite distance leads to a node
//!    whose distance is above the tail's distance plus the weight. This also proves that
//!    the source cannot reach the nodes at infinite distance.
//! 5. Tight parents: every other node at a finite distance has a parent edge that enters
//!    it from a node at a finite distance, and its distance is that node's distance plus
//!    the weight. A node at infinite distance has no parent.
//! 6. No cycle among the parents. Zero cycles allow a cycle of tight arcs whose distances
//!    are all too low, so tightness alone is not enough.
//!
//! Steps 3 and 4 give, by induction along any path from the source, that each claimed
//! distance is at most every path's sum. In exact arithmetic the inequalities of step 4
//! around a cycle that the source reaches add up to a total weight of at least zero, so
//! they also prove that the source reaches no negative cycle. Steps 5 and 6 make each
//! finite distance the sum of a real path, the one its parents trace back to the source.
//! So the claimed distances are the shortest. On `i64` this is a proof. On `f64` it
//! proves that the distances are the least path sums in the arithmetic of `f64`, but not
//! that no negative cycle is reachable, as [its section](self#f64) shows. It is a proof
//! as on `i64` when the weights and the claimed distances are integers and kW is at most
//! 2⁵³.
//!
//! [`Instance::check_negative_cycle`] confirms a [`NegativeCycle`] from the input alone.
//! It requires, in this order:
//!
//! 1. At least one edge and at most n, as many as a simple cycle can have.
//! 2. A start that is a node of the graph.
//! 3. Edges of the graph with finite weights, each usable from the node where the one
//!    before it ends, the first from the start and the last back into it.
//! 4. Weights whose sum, added from zero in cycle order, is below zero.
//! 5. A start that the source reaches by usable arcs of finite weight. A breadth-first
//!    search over the graph's arcs confirms it.
//!
//! On `i64` this proves that the source reaches a cycle of negative total weight, so no
//! shortest paths exist. On `f64` it proves the sum negative in the arithmetic of `f64`
//! only, which neither excludes shortest paths of another order of addition nor proves
//! the exact sum negative. It is a proof as on `i64` when the weights are integers and kW
//! is at most 2⁵³.
//!
//! [`Instance::check_cycle`] confirms a [`Cycle`] by steps 1 to 3 alone, which prove that
//! the edges of finite weight close a cycle, so the graph has no topological order.
//!
//! The [`SolutionChecker`](campion_core::SolutionChecker) implementation runs the check of
//! shortest paths and recomputes [`distance_sum`] as the cost.
//!
//! # Point-to-point answers
//!
//! [`Instance::check_point_to_point`] confirms an answer between the source s and a target
//! t on `i64`: a distance D, or `None` if t is unreachable, a path of edge ids, and a
//! [`PointToPointEvidence`]. It requires, in this order:
//!
//! 1. A target that is a node of the graph.
//! 2. Evidence of the kind the answer needs: a potential p for a distance, an unreachable
//!    set S for `None`.
//!
//! For a distance D it then requires:
//!
//! 3. Edges of the graph with finite weights, each usable from the node where the one
//!    before it ends, the first from s. No node may repeat, s included, the path must end
//!    at t, and its weights must add up to D.
//! 4. One value per node, with p(t) − p(s) = D.
//! 5. p(v) − p(u) ≤ w for every arc u → v of finite weight w, and for an edge of a
//!    [`Graph`] in both orientations.
//!
//! For `None` it then requires:
//!
//! 3. An empty path.
//! 4. One flag per node, and a set S that holds s but not t.
//! 5. No arc of finite weight from a node in S to a node outside it, and for an edge of a
//!    [`Graph`] in neither orientation.
//!
//! Adding the inequalities of step 5 along any walk s = u₀ → u₁ → … → u_k = t of finite
//! arcs, the potentials telescope: the walk weighs at least p(t) − p(s) = D. So no walk
//! from s to t weighs less than D, and step 3 gives a path that weighs D. D is therefore
//! the distance and the path a shortest one. The argument uses no sign of a weight, so it
//! holds for negative weights too. For `None`, a walk from s starts in S, and step 5 keeps
//! each next node of a walk along arcs of finite weight in S, so no such walk reaches t.
//!
//! The check computes every difference of potentials and the sum of the path in `i128`. A
//! difference of two `i64` values is below 2⁶⁴ in magnitude, and step 3 adds at most
//! n − 1 weights, as many as a simple path has, which sum to below 2⁹⁵ in magnitude. So
//! nothing overflows, any `i64` serves as a value of a potential, and the check needs no
//! range bound. It takes O(n + m) time and one flag per node for the nodes the path
//! visits. It runs no search, so unlike
//! [`check_query`](crate::contraction_hierarchy::check_query) it does not repeat the work
//! of Dijkstra's algorithm.
//!
//! # Longest paths
//!
//! [`dag_paths::longest_paths`](crate::dag_paths::longest_paths) returns [`LongestPaths`]:
//! the greatest sum along a path from the source to each node, or `None` for a node the
//! source cannot reach, since [`Cost`] has no negative infinity. A longest path exists
//! wherever the source reaches no cycle of positive total weight, and in a graph with no
//! cycle at all it is always simple.
//!
//! Longest paths are the shortest paths of the negated weights, and
//! [`Instance::check_longest_paths`] reduces to the check of shortest paths that way:
//!
//! 1. It refuses a claimed length that is infinite, NaN or negative infinity, or finite
//!    and above L in magnitude, as [`Violation::DistanceOutOfRange`], before it negates
//!    anything. Every length it negates is then at most L in magnitude, so its negation is
//!    exact and finite. This is what excludes `i64::MIN`: it has no negation in `i64`, and
//!    [`Cost::minus`] would saturate it to `i64::MAX`, which is infinity and would read as
//!    a node the source cannot reach.
//! 2. It negates every finite weight and keeps every infinite one, which stays an absent
//!    edge. Negation keeps every magnitude, so W, k and L are those of the instance and the
//!    negated weights pass the range rule too. `i64::MIN` is never a weight to negate,
//!    because its magnitude is infinite on `i64` and the range rule refuses it.
//! 3. It turns `None` into infinity and every other length into its negation, and runs the
//!    check of shortest paths on the negated instance. A [`Violation::ShorterArc`] there is
//!    an edge that gives a longer path here, and is reported as [`Violation::LongerArc`].
//!    Every other violation keeps its meaning, with a node's length for its distance.
//!
//! Negation is exact on both types, and rounding to nearest is symmetric, so on `f64` the
//! sum of negated weights in path order is the negation of the sum of the weights. The
//! reduction is therefore as strong as the check of shortest paths, on either type: on
//! `i64` a passed check proves the lengths the longest and that the source reaches no
//! positive cycle, and on `f64` it proves them the greatest path sums in the arithmetic of
//! `f64`, as [its section](self#f64) says of shortest paths.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::Cost;
use campion_graph::{ArcId, Digraph, EdgeId, Graph, NodeId};

mod check;
mod point_to_point;

pub use check::{CycleViolation, Violation};
pub use point_to_point::{PointToPointEvidence, PointToPointViolation};

/// A graph with validated weights and a source, which is what a solve takes and what a
/// claimed result is checked against.
///
/// It borrows both, so one graph can serve many weightings and sources. The adapters in
/// `runner` use the file's owned `WeightedDigraph`, because a runner instance cannot
/// borrow.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a, C> {
    network: Network<'a>,
    weights: &'a [C],
    source: NodeId,
    /// The largest finite distance magnitude a check accepts, which is L as
    /// [the module](self#range) defines it.
    distance_limit: C,
    first_negative_edge: Option<EdgeId>,
}

impl<'a, C: Cost + Copy> Instance<'a, C> {
    /// Prepares a solve on `graph`, whose edges run from source to target. It checks, in
    /// this order, that there is one weight per edge, that every weight is valid, that
    /// `source` is a node, that the cost is scalar, and that the weights are in the range
    /// [the module](self#range) gives. It allocates nothing.
    pub fn directed(graph: &'a Digraph, weights: &'a [C], source: NodeId) -> Result<Self, PathError> {
        Self::new(Network::Directed(graph), weights, source)
    }

    /// Prepares a solve on `graph`, whose edges run both ways, with the checks of
    /// [`directed`](Self::directed).
    pub fn undirected(graph: &'a Graph, weights: &'a [C], source: NodeId) -> Result<Self, PathError> {
        Self::new(Network::Undirected(graph), weights, source)
    }

    fn new(network: Network<'a>, weights: &'a [C], source: NodeId) -> Result<Self, PathError> {
        confirm_weights(network, weights)?;
        let nodes = network.node_count();
        if source.index() >= nodes as usize {
            return Err(PathError::UnknownSource { source, nodes });
        }
        Self::with_valid_weights(network, weights, source)
    }

    /// Prepares an instance for every source at once, as
    /// [`all_pairs`](crate::all_pairs) needs, with the checks of [`directed`](Self::directed)
    /// but the source's. Its source is node 0, which a graph with no node lacks, so it
    /// serves only through [`with_source`](Self::with_source).
    pub(crate) fn for_every_source(network: Network<'a>, weights: &'a [C]) -> Result<Self, PathError> {
        confirm_weights(network, weights)?;
        Self::with_valid_weights(network, weights, NodeId::new(0))
    }

    /// Reuses the validated weights with a new source in constant time.
    /// Panics if `source` is outside the graph.
    pub fn with_source(&self, source: NodeId) -> Self {
        assert!(
            source.index() < self.network.node_count() as usize,
            "the source is a node"
        );
        Self { source, ..*self }
    }

    /// Builds the instance once [`confirm_weights`] has passed, applying the range rule.
    fn with_valid_weights(network: Network<'a>, weights: &'a [C], source: NodeId) -> Result<Self, PathError> {
        if C::ZERO.components().is_some() {
            return Err(PathError::VectorWeights);
        }
        let edge_at = |position: usize| EdgeId::new(position as u32);
        let distance_limit =
            distance_limit(largest_magnitude(weights), network.node_count()).ok_or(PathError::Overflow)?;
        Ok(Self {
            network,
            weights,
            source,
            distance_limit,
            first_negative_edge: weights.iter().position(|&weight| weight < C::ZERO).map(edge_at),
        })
    }

    /// Returns the first edge whose weight is below zero, or `None` if there is none. On
    /// `f64`, −0.0 is not below zero.
    pub fn first_negative_edge(&self) -> Option<EdgeId> {
        self.first_negative_edge
    }

    pub(crate) fn network(&self) -> Network<'a> {
        self.network
    }

    /// Returns the validated weights in edge order.
    pub fn weights(&self) -> &'a [C] {
        self.weights
    }

    pub(crate) fn source(&self) -> NodeId {
        self.source
    }

    pub(crate) fn distance_limit(&self) -> C {
        self.distance_limit
    }

    /// Returns the weights with every finite one negated and every infinite one kept,
    /// which [`reweighted`](Self::reweighted) takes for longest paths.
    pub(crate) fn negated_weights(&self) -> Vec<C> {
        let negate = |&weight: &C| {
            if weight.is_infinite() {
                weight
            } else {
                C::ZERO.minus(weight)
            }
        };
        self.weights.iter().map(negate).collect()
    }

    /// Returns this instance with `weights` in place of its own, which must have the same
    /// magnitudes, as [`negated_weights`](Self::negated_weights) gives.
    pub(crate) fn reweighted<'b>(&self, weights: &'b [C]) -> Instance<'b, C>
    where
        'a: 'b,
    {
        Instance::new(self.network, weights, self.source)
            .expect("weights of the same magnitudes pass the checks that these passed")
    }
}

/// Confirms that there is one weight per edge and that every weight is valid.
fn confirm_weights<C: Cost + Copy>(network: Network<'_>, weights: &[C]) -> Result<(), PathError> {
    let edges = network.edges().len();
    if weights.len() != edges {
        return Err(PathError::WeightCount {
            edges,
            weights: weights.len(),
        });
    }
    match weights.iter().position(|weight| !weight.is_valid()) {
        Some(position) => Err(PathError::InvalidWeight {
            edge: EdgeId::new(position as u32),
        }),
        None => Ok(()),
    }
}

/// Returns the magnitude of a finite cost. On `i64` the magnitude of `i64::MIN` is
/// infinity, which the range rule then refuses.
pub(crate) fn magnitude<C: Cost + Copy>(cost: C) -> C {
    if cost < C::ZERO { C::ZERO.minus(cost) } else { cost }
}

/// Returns W, the largest magnitude of a finite weight, or zero if no weight is finite.
pub(crate) fn largest_magnitude<C: Cost + Copy>(weights: &[C]) -> C {
    weights
        .iter()
        .filter(|weight| !weight.is_infinite())
        .map(|&weight| magnitude(weight))
        .fold(
            C::ZERO,
            |largest, weight| if weight > largest { weight } else { largest },
        )
}

/// Returns L = kW / 2 for the largest finite weight magnitude W of a graph of `nodes`
/// nodes, or `None` if kW is not finite, as [the module](self#range) defines k. Doubling
/// is exact on both cost types until it reaches infinity.
pub(crate) fn distance_limit<C: Cost + Copy>(largest: C, nodes: u32) -> Option<C> {
    let doublings = (4 * u64::from(nodes)).next_power_of_two().ilog2();
    let mut limit = largest;
    for _ in 1..doublings {
        limit = limit.plus(limit);
    }
    (!limit.plus(limit).is_infinite()).then_some(limit)
}

/// A graph of either kind, as the searches, the checks and the oracle see it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Network<'a> {
    Directed(&'a Digraph),
    Undirected(&'a Graph),
}

impl<'a> Network<'a> {
    pub(crate) fn node_count(self) -> u32 {
        match self {
            Self::Directed(graph) => graph.node_count(),
            Self::Undirected(graph) => graph.node_count(),
        }
    }

    pub(crate) fn edges(self) -> &'a [[NodeId; 2]] {
        match self {
            Self::Directed(graph) => graph.edges(),
            Self::Undirected(graph) => graph.edges(),
        }
    }

    /// Returns whether an edge runs from its first end to its second only.
    pub(crate) fn is_directed(self) -> bool {
        matches!(self, Self::Directed(_))
    }

    pub(crate) fn head(self, arc: ArcId) -> NodeId {
        match self {
            Self::Directed(graph) => graph.head(arc),
            Self::Undirected(graph) => graph.head(arc),
        }
    }

    /// Returns the arcs a path can take from `node`, sorted by head, then arc id.
    pub(crate) fn search_arcs(self, node: NodeId) -> &'a [ArcId] {
        match self {
            Self::Directed(graph) => graph.out_arcs(node),
            Self::Undirected(graph) => graph.arcs(node),
        }
    }

    /// Returns the arcs a path can take into `node`, each leaving `node` against its edge,
    /// so that its head is where the path comes from. They are sorted by head, then arc id.
    pub(crate) fn reverse_search_arcs(self, node: NodeId) -> &'a [ArcId] {
        match self {
            Self::Directed(graph) => graph.in_arcs(node),
            Self::Undirected(graph) => graph.arcs(node),
        }
    }

    /// Returns how many arcs a search can take in all: one per directed edge and two per
    /// undirected one.
    pub(crate) fn arc_count(self) -> usize {
        match self {
            Self::Directed(graph) => graph.edge_count() as usize,
            Self::Undirected(graph) => 2 * graph.edge_count() as usize,
        }
    }

    /// Returns the node from which `edge` enters `node`, or `None` if it cannot enter it.
    pub(crate) fn tail_entering(self, edge: EdgeId, node: NodeId) -> Option<NodeId> {
        let [first, second] = self.edges()[edge.index()];
        if second == node {
            Some(first)
        } else if first == node && !self.is_directed() {
            Some(second)
        } else {
            None
        }
    }

    /// Returns the node that `edge` leads to from `node`, or `None` if it cannot leave it.
    pub(crate) fn head_leaving(self, edge: EdgeId, node: NodeId) -> Option<NodeId> {
        let [first, second] = self.edges()[edge.index()];
        if first == node {
            Some(second)
        } else if second == node && !self.is_directed() {
            Some(first)
        } else {
            None
        }
    }
}

/// The shortest paths from a source to every node. On `f64` each distance is the least
/// sum along a path in the arithmetic of `f64`, which can differ from the exact distance
/// by rounding, and rounding can hide a negative cycle, as the
/// [module documentation](self#f64) says.
#[derive(Debug, Clone, PartialEq)]
pub struct ShortestPaths<C> {
    /// Each node's distance from the source, indexed by [`NodeId`], or infinity for a
    /// node the source cannot reach. The distances are also feasible potentials, which
    /// is what the check confirms.
    pub distances: Vec<C>,
    /// Each node's parent edge, indexed by [`NodeId`]: the edge by which a shortest path
    /// enters it. Following parents back from a node traces a shortest path from the
    /// source. The source and the nodes it cannot reach have none.
    pub parents: Vec<Option<EdgeId>>,
}

/// The longest paths from a source to every node. On `f64` each length is the greatest
/// sum along a path in the arithmetic of `f64`, as the
/// [module documentation](self#longest-paths) says.
#[derive(Debug, Clone, PartialEq)]
pub struct LongestPaths<C> {
    /// Each node's length, the greatest sum along a path from the source, indexed by
    /// [`NodeId`], or `None` for a node the source cannot reach.
    pub lengths: Vec<Option<C>>,
    /// Each node's parent edge, indexed by [`NodeId`]: the edge by which a longest path
    /// enters it. The source and the nodes it cannot reach have none.
    pub parents: Vec<Option<EdgeId>>,
}

/// A cycle of edges, from its start. [`dag_paths`](crate::dag_paths) returns one of edges
/// of finite weight, which shows that the graph has no topological order, and the source
/// need not reach it. [`girth`](crate::girth) returns a shortest one, which reuses no edge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cycle {
    /// The node where the cycle starts and ends.
    pub start: NodeId,
    /// The edges in cycle order, as in a [`NegativeCycle`]. A self-loop is a cycle of one
    /// edge, and an undirected edge a cycle of two, there and back.
    pub edges: Vec<EdgeId>,
}

impl Display for Cycle {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the graph has a cycle of {} edges through node {}",
            self.edges.len(),
            self.start.index()
        )
    }
}

impl Error for Cycle {}

/// A cycle of negative total weight that the source reaches, which on `i64` proves that
/// no shortest paths exist. On `f64` the total, summed from zero in cycle order, is
/// negative in the arithmetic of `f64` only, as the [module documentation](self#f64)
/// says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegativeCycle {
    /// The node where the cycle starts and ends.
    pub start: NodeId,
    /// The edges in cycle order: the first leaves `start`, each later one leaves the node
    /// where the one before it ends, and the last enters `start`. An undirected edge can
    /// appear twice, there and back.
    pub edges: Vec<EdgeId>,
}

/// Returns the sum of the finite `distances`, which is the cost of a result, or `None` if
/// it overflows.
///
/// It adds in two parts, in ascending node order from zero: the distances that are not
/// below zero, and the magnitudes of the negative ones. Each part only grows, exactly on
/// `i64` and by monotone rounding on `f64`, and infinity absorbs every later sum, so a
/// finite part shows that none of its additions overflowed. It returns `None` if either
/// part reaches infinity, which on `i64` includes one that lands exactly on `i64::MAX`,
/// even if the parts would cancel. Otherwise the result is the first part minus the
/// second, which is in range. Every distance must be infinite or finite, as a solve
/// gives and a passed check confirms. On `f64` the sum is rounded in that order. It is
/// exact when the distances are integers and the sum of their magnitudes is at most 2⁵³,
/// which kW at most 2⁵³ does not ensure, since the sum can reach about n²W / 2.
pub fn distance_sum<C: Cost + Copy>(distances: &[C]) -> Option<C> {
    debug_assert!(
        distances.iter().all(|distance| distance.is_valid()),
        "distances are infinite or finite"
    );
    let finite = || distances.iter().copied().filter(|distance| !distance.is_infinite());
    let part = |costs: &mut dyn Iterator<Item = C>| {
        let sum = costs.fold(C::ZERO, |sum, cost| sum.plus(cost));
        (!sum.is_infinite()).then_some(sum)
    };
    let positive = part(&mut finite().filter(|&distance| distance >= C::ZERO))?;
    let negative = part(&mut finite().filter(|&distance| distance < C::ZERO).map(magnitude))?;
    Some(positive.minus(negative))
}

/// The reason an [`Instance`] could not be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathError {
    /// The cost is a vector, such as `Lex`, whose trailing components the range rule
    /// cannot bound, so path search refuses it.
    VectorWeights,
    /// The slice does not have one weight per edge.
    WeightCount { edges: usize, weights: usize },
    /// The weight of this edge is NaN or negative infinity.
    InvalidWeight { edge: EdgeId },
    /// The graph has no node `source`.
    UnknownSource { source: NodeId, nodes: u32 },
    /// The weights are too large in magnitude for the arithmetic to stay clear of
    /// saturation, as the [module documentation](self#range) describes.
    Overflow,
}

impl Display for PathError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WeightCount { edges, weights } => {
                write!(formatter, "the graph has {edges} edges but {weights} weights")
            }
            Self::InvalidWeight { edge } => write!(formatter, "edge {} has an invalid weight", edge.index()),
            Self::UnknownSource { source, nodes } => {
                write!(
                    formatter,
                    "the graph has {nodes} nodes and no source {}",
                    source.index()
                )
            }
            Self::VectorWeights => write!(formatter, "path search requires scalar weights"),
            Self::Overflow => write!(formatter, "the weights could overflow the cost type"),
        }
    }
}

impl Error for PathError {}
