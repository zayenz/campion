//! Minimum spanning arborescences of a [`Digraph`].
//!
//! An arborescence from a root gives every other node exactly one edge entering it, so
//! that following those edges back from any node ends at the root. A minimum arborescence
//! has the lowest total weight of all arborescences from that root, which makes it the
//! directed counterpart of a minimum spanning tree.
//!
//! [`Instance`] takes a graph, a weight per [`EdgeId`] and a root, and
//! [`minimum_arborescence`] solves it. Any [`Cost`] type serves:
//!
//! ```
//! use campion_graph::arborescence::{ArborescenceOutcome, Instance, minimum_arborescence};
//! use campion_graph::{Digraph, EdgeId, NodeId};
//!
//! // Nodes 1 and 2 form a cheap cycle, which the root must break into.
//! let graph = Digraph::from_edges(3, &[0, 0, 1, 2], &[1, 2, 2, 1])?;
//! let weights = [5_i64, 7, 1, 1];
//! let instance = Instance::new(&graph, &weights, NodeId::new(0))?;
//!
//! let ArborescenceOutcome::Optimal(found) = minimum_arborescence(&instance) else {
//!     panic!("the root reaches every node");
//! };
//! assert_eq!(found.edges, [EdgeId::new(0), EdgeId::new(2)]);
//! assert_eq!(found.weight, 6);
//! assert_eq!(instance.check_optimal(&found.edges, &found.duals), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! An arc is *usable* when its weight is finite, it is no self-loop and it does not
//! enter the root. Only usable arcs exist for the solve, the checks and the oracle.
//!
//! - Weights can have any sign. An arborescence has one arc per node but the root, so a
//!   cycle of negative weight needs no special care.
//! - An infinite weight makes its arc absent.
//! - A self-loop is inert, as everywhere in this crate, and no arborescence has an arc
//!   into its root. Neither counts towards [the range](self#range), whatever its weight.
//! - Parallel arcs are kept, each with its own id.
//! - If the root cannot reach a node along usable arcs, the outcome is
//!   [`ArborescenceOutcome::Infeasible`], which lists every such node.
//! - A single node gives no edges and a weight of zero.
//!
//! The result is a function of the input, so a repeated call returns the same result.
//! Permuting the edges can change which of several tied arborescences wins, because the
//! (cost, edge id) guarantee of [`spanning`](crate::spanning) does not hold for
//! [`minimum_arborescence`]. With `i64` the weight stays the same. With `f64` it can differ
//! by rounding, as [its section](self#f64) says.
//!
//! [`k_best_arborescences`] lists the k cheapest arborescences, and orders ties by edge ids,
//! as [its section](self#k-best-arborescences) says.
//!
//! Both solves run to completion, so they take no limits.
//!
//! # The algorithm
//!
//! Tarjan's form of the algorithm of Chu and Liu, Edmonds and Bock, with heaps merged
//! smaller into larger, in O(n + m log² m) time for n nodes and m edges, so
//! O(n + m log² n) on a simple graph. Each node starts as a set of its own, holding a
//! heap of the arcs entering it. The search walks backwards from a set along the cheapest
//! arc entering it, and subtracts that arc's cost from every arc entering the set, which
//! a per-set offset does at once. The amount subtracted is
//! the set's dual. A walk that returns to itself has found a cycle of arcs of reduced
//! cost zero, so it contracts that cycle into a new set and carries on from there. A walk
//! that reaches the root, or a set already joined to the root, is finished.
//!
//! Nothing changes the graph. A [`UnionFind`](crate::UnionFind) maps an arc's tail to its
//! current set at each lookup, and a contraction keeps the largest heap and moves the
//! others into it. Nothing recurses, so deep nesting cannot overflow the thread's stack.
//!
//! Sets are numbered as they appear, so that every set has a higher id than its members.
//! Each set selects exactly one arc, so the forest of sets is also the forest of selected
//! arcs of Camerini, Fratta and Maffioli: the arc entering a contracted set is the parent
//! of the arcs of its cycle.
//!
//! The arcs of the result come from that forest, in descending order of set id. An arc
//! selected by a set that is still undecided stays, and it replaces the selection of
//! every set below that set on the way down to its head, because those are the sets it
//! enters. A set's ancestors have higher ids, and only they can drop it, so its fate is
//! known when its turn comes. This walk takes O(n) time, and sorting the result
//! O(n log n). Tarjan's paper instead searches all the selected arcs from the root, and
//! that is wrong: the arc entering a nested cycle
//! can leave two simple paths to a node, and only one of them is optimal.
//!
//! - Y. J. Chu and T. H. Liu, On the shortest arborescence of a directed graph, Science
//!   Sinica 14, 1965.
//! - J. Edmonds, Optimum branchings, Journal of Research of the National Bureau of
//!   Standards 71B, 1967.
//! - F. Bock, An algorithm to construct a minimum directed spanning tree in a directed
//!   network, in Developments in Operations Research, 1971.
//! - R. E. Tarjan, Finding optimum branchings, Networks 7, 1977.
//! - P. M. Camerini, L. Fratta and F. Maffioli, A note on finding optimum branchings,
//!   Networks 9, 1979.
//! - M. Böther, O. Kißig and C. Weyand, Efficiently computing directed minimum spanning
//!   trees, ALENEX 2023.
//!
//! # Range
//!
//! [`Cost::plus`] saturates, so entry refuses weights that could reach the end of the
//! range, as [`ArborescenceError::Overflow`], even when the arborescence would fit. With W
//! the largest magnitude of a usable weight and k the product of 16 and n rounded up to
//! a power of two, kW must stay finite. So with three nodes the largest `i64` magnitude
//! accepted is 2⁵⁷ − 1. For a lexicographic weight the rule also bounds each component
//! on its own, with W the largest absolute component of a usable weight, as in
//! [assignment](crate::assignment#range). The dual bounds show that nothing saturates
//! inside that rule:
//!
//! 1. The dual of a node is the weight of an arc entering it, so it is at most W in
//!    magnitude.
//! 2. The reduced cost of an arc starts at its weight less that dual, which lies between
//!    0 and 2W. Every later dual is the least reduced cost entering a set, so it is never
//!    negative, and a reduced cost only falls and stays at zero or above.
//! 3. So the dual of a contracted set lies between 0 and 2W. It can reach 2W: arcs from
//!    0 to 1 and to 2 of weight W, and arcs between 1 and 2 of weight −W, give the two
//!    nodes −W each and their cycle 2W.
//! 4. Every contracted set has at least two members and none holds the root, so there are
//!    at most n − 2 of them. An offset sums the duals of a chain of nested sets, so it is
//!    at most W + 2(n − 2)W in magnitude, and a stored key adds at most 2W. All are below
//!    2nW.
//! 5. An arborescence weighs at most nW in magnitude. A claimed dual is refused beyond 2W,
//!    which is what keeps a check's arithmetic safe, because claims are unbounded input.
//!    There are at most 2n − 2 sets, so a sum over them stays within 4nW.
//! 6. So every value stays within 4nW, below kW. This rule is shared with
//!    [`assignment`](crate::assignment), which needs its whole margin.
//!
//! # `f64`
//!
//! The arcs of a result depend only on which arc each set selected, so a solve on `f64`
//! always returns an arborescence, and no code depends on the sign of a key. Rounding can
//! still make a dual slightly negative or a key slightly wrong, so the arborescence can
//! be slightly heavier than the lightest, and the exact [`Instance::check_optimal`] can
//! refuse it. There is no tolerance and no clamp.
//!
//! When the weights are integers and 4nW is below 2⁵³, every value of a solve is an
//! integer that `f64` holds. The result is then minimum and its own duals prove it, as on
//! `i64`. A check of other duals is a proof only if their values are integers too, because
//! sums of fractions can round. Otherwise "minimum" in these pages means minimum up to
//! rounding, and the checks of duals are advisory.
//!
//! # Checking
//!
//! [`Instance`] reads the raw input and shares nothing with [`minimum_arborescence`] but the
//! rule for a usable arc. [`k_best_arborescences`] also shares the paid amount below, which
//! gives its bounds. The [`SolutionChecker`](campion_core::SolutionChecker) implementation
//! confirms that a claim is an arborescence and recomputes its weight.
//! [`Instance::check_optimal`] also takes the [`Duals`] and proves it minimum on `i64`,
//! and on `f64` as [its section](self#f64) says.
//!
//! The duals give each set a value y, a credit on every arc entering the set, meaning its
//! tail is outside and its head inside. An arc's *paid* amount is the sum of y over the
//! sets it enters. For any arborescence T′ and the claimed T,
//!
//! ```text
//! w(T′) ≥ Σ paid(a) over a in T′         (no arc is overpaid)
//!       = Σ y(X) · |arcs of T′ entering X|
//!       ≥ Σ y(X)
//!       = w(T)                           (the totals agree)
//! ```
//!
//! The second inequality holds because a set of one node is entered exactly once,
//! whatever the sign of y, and any other set is entered at least once and has y ≥ 0. That
//! is why negative weights need no shift. For non-negative weights this is the theorem of
//! Bock and Fulkerson.
//!
//! So a check requires, in this order, that the claim is an arborescence; that the sets
//! form a forest of nonempty sets without the root; that every value is finite, within
//! 2W and not negative on a contracted set; that no arc is overpaid; and that the values
//! add up to the claim's weight. Each contracted set must have at least two members,
//! because an empty set is entered by nothing, so a positive value on one would pad the
//! total and let a heavier arborescence pass. The check also refuses a certificate from
//! another source whose duals exceed 2W, which is conservative and never unsound.
//!
//! A check walks up the forest for each arc, so it takes O(nm) time in the worst case,
//! and far less when arcs join nearby sets.
//!
//! [`Instance::check_unreachable`] proves an infeasible outcome on `i64` and on `f64`
//! alike, because it adds nothing: an arborescence would need an arc into any set of
//! nodes without the root, so a set that no usable arc enters rules them all out.
//!
//! - D. R. Fulkerson, Packing rooted directed cuts in a weighted directed graph,
//!   Mathematical Programming 6, 1974.
//!
//! # K-best arborescences
//!
//! [`k_best_arborescences`] lists the k cheapest distinct arborescences of an [`Instance`].
//! Only usable arcs exist, as above. Two arborescences are distinct when their sets of edges
//! differ, so those that differ only in which of several parallel arcs they use are listed
//! apart. If fewer than k exist, the list holds them all. If the root cannot reach a node,
//! the outcome is [`ArborescenceOutcome::Infeasible`], even for a k of zero.
//!
//! Arborescences are in ascending order of weight, and those of equal weight in
//! lexicographic order of their edge ids, each one's in ascending order. The first is
//! therefore not always the one that [`minimum_arborescence`] returns. With root 0 and the
//! arcs 0 = 2→1 of weight 0, 1 = 0→1 of weight 1, 2 = 0→2 of weight 1 and 3 = 1→2 of weight
//! 0, both {0, 2} and {1, 3} weigh 1. The list starts with {0, 2}, and
//! [`minimum_arborescence`] returns {1, 3}.
//!
//! The search partitions the arborescences, as Camerini, Fratta and Maffioli do. They branch
//! only on the arcs of a part's minimum arborescence. That finds the right weights, but not
//! this order of ties, because the solve does not find the first of several minimum ones. So
//! this search decides every arc in ascending id order: a part holds the arborescences that
//! agree on which arcs they use up to the last one decided. Two parts in the queue decide
//! some arc differently. The first such arc settles how the edge ids of their arborescences
//! compare, whichever is taken from each. So ordering the parts by the weight and edge ids of
//! their minimum arborescences puts the part with the first arborescence first, even if its
//! minimum arborescence is another one of the same weight.
//!
//! To list the first arborescence of the first part, the search decides its open arcs one by
//! one. Each decision splits the part in two, the half that comes first goes on, and the
//! other joins the queue. The minimum of the part serves one half, and a new solve finds that
//! of the other: an arc is forbidden by an infinite weight, and forced by forbidding every
//! other arc into its head. When the arcs run out, one arborescence is left.
//!
//! The duals show that some of these solves are not needed. By the argument
//! [above](self#checking), an arborescence of the part that uses arc a weighs at least the
//! part's minimum plus w(a) − paid(a). A half is skipped if this bound shows that it does not
//! come first and that the queue already holds enough parts of lower weight. The bound adds
//! at most 2W to a weight of at most nW, so it stays inside [the range](self#range).
//!
//! For n nodes and m edges each listed arborescence takes at most one solve per usable arc,
//! so at most O(m(n + m log² m)) time, and as many insertions into the queue of
//! O(n log k + k) time each. The bound saves little when most weights are equal. The queue
//! holds at most as many parts as there are arborescences still to list, each of O(n) size.
//!
//! The order is exact on integer and lexicographic costs. An `f64` total is rounded, so
//! arborescences of equal or nearly equal weight can be listed out of order, and one near
//! the k-th weight can be missing from the list. None is listed twice, and a k above their
//! number still lists them all. Integer weights within the bound of [`f64`](self#f64) give
//! the list of `i64`.
//!
//! No certificate comes with the list. Tests compare the whole list, edges and weights, with
//! [`brute_force::k_best_arborescences`](crate::brute_force::k_best_arborescences) on small
//! graphs.
//!
//! - P. M. Camerini, L. Fratta and F. Maffioli, The k best spanning arborescences of a
//!   network, Networks 10, 1980.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_core::Cost;

use crate::assignment::{fits_range, magnitude};
use crate::spanning::checked_total;
use crate::{Digraph, EdgeId, NodeId};

mod check;
mod k_best;
mod tarjan;

pub use check::Violation;
pub use k_best::k_best_arborescences;

/// A digraph with validated weights and a root, which is what a solve takes and what a
/// claimed arborescence is checked against.
///
/// It borrows both, so one graph can serve many weightings. The adapter in `runner` uses
/// the file's owned `WeightedDigraph`, because a runner instance cannot borrow.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a, C> {
    graph: &'a Digraph,
    weights: &'a [C],
    root: NodeId,
    /// The largest dual a check accepts, which is 2W as [the module](self#range) defines
    /// it.
    dual_limit: C,
}

impl<'a, C: Cost + Copy> Instance<'a, C> {
    /// Checks that `weights` holds one valid weight per edge of `graph`, that `root` is a
    /// node of it, and that the usable weights are in the range the
    /// [module documentation](self#range) gives. Weights that no arborescence can use
    /// need only be valid.
    pub fn new(graph: &'a Digraph, weights: &'a [C], root: NodeId) -> Result<Self, ArborescenceError> {
        let edges = graph.edge_count() as usize;
        if weights.len() != edges {
            return Err(ArborescenceError::WeightCount {
                edges,
                weights: weights.len(),
            });
        }
        if let Some(position) = weights.iter().position(|weight| !weight.is_valid()) {
            return Err(ArborescenceError::InvalidWeight {
                edge: EdgeId::new(position as u32),
            });
        }
        let nodes = graph.node_count();
        if root.index() >= nodes as usize {
            return Err(ArborescenceError::UnknownRoot { root, nodes });
        }
        let unlimited = Self {
            graph,
            weights,
            root,
            dual_limit: C::ZERO,
        };
        if !fits_range(nodes, unlimited.usable_weights()) {
            return Err(ArborescenceError::Overflow);
        }
        let largest =
            unlimited.usable_weights().map(magnitude).fold(
                C::ZERO,
                |largest, weight| if weight > largest { weight } else { largest },
            );
        Ok(Self {
            dual_limit: largest.plus(largest),
            ..unlimited
        })
    }

    pub(crate) fn graph(&self) -> &'a Digraph {
        self.graph
    }

    pub(crate) fn weights(&self) -> &'a [C] {
        self.weights
    }

    pub(crate) fn root(&self) -> NodeId {
        self.root
    }

    /// Returns this instance with `weights` in place of its own, without the checks of
    /// [`new`](Self::new). Each weight must be the instance's own or infinite, as in a
    /// subproblem that forbids arcs, so those checks still hold.
    fn with_weights<'b>(&self, weights: &'b [C]) -> Instance<'b, C>
    where
        'a: 'b,
    {
        debug_assert_eq!(weights.len(), self.weights.len());
        Instance { weights, ..*self }
    }

    /// Returns whether `edge` is an arc of the model: finite, no self-loop, and not
    /// entering the root.
    pub(crate) fn is_usable(&self, edge: EdgeId) -> bool {
        let [tail, head] = self.graph.ends(edge);
        tail != head && head != self.root && !self.weights[edge.index()].is_infinite()
    }

    /// Returns the usable arcs in ascending id order.
    fn usable_edges(&self) -> impl Iterator<Item = EdgeId> {
        (0..self.graph.edge_count())
            .map(EdgeId::new)
            .filter(|&edge| self.is_usable(edge))
    }

    fn usable_weights(&self) -> impl Iterator<Item = C> {
        self.usable_edges().map(|edge| self.weights[edge.index()])
    }

    /// Returns the nodes that the root cannot reach along usable arcs, in ascending order.
    fn unreachable_nodes(&self) -> Vec<NodeId> {
        let mut is_reached = vec![false; self.graph.node_count() as usize];
        is_reached[self.root.index()] = true;
        let mut pending = vec![self.root];
        while let Some(node) = pending.pop() {
            for (&arc, &head) in zip(self.graph.out_arcs(node), self.graph.out_neighbours(node)) {
                if self.is_usable(arc.edge()) && !is_reached[head.index()] {
                    is_reached[head.index()] = true;
                    pending.push(head);
                }
            }
        }
        (0..self.graph.node_count())
            .map(NodeId::new)
            .filter(|node| !is_reached[node.index()])
            .collect()
    }
}

/// Finds a minimum arborescence of `instance`, up to rounding on `f64` as the
/// [module documentation](self#f64) says, or every node the root cannot reach.
pub fn minimum_arborescence<C: Cost + Copy>(instance: &Instance<'_, C>) -> ArborescenceOutcome<Arborescence<C>> {
    let unreachable = instance.unreachable_nodes();
    if !unreachable.is_empty() {
        return ArborescenceOutcome::Infeasible { unreachable };
    }
    let (edges, duals) = tarjan::contract_and_expand(instance);
    let weights = edges.iter().map(|edge| instance.weights[edge.index()]);
    let weight = checked_total(weights).expect("the range rule keeps an arborescence's weight within nW");
    ArborescenceOutcome::Optimal(Arborescence { edges, weight, duals })
}

/// The result of a solve.
#[derive(Debug, Clone, PartialEq)]
pub enum ArborescenceOutcome<A> {
    /// What the solve was asked for: a minimum arborescence or the k cheapest, up to
    /// rounding on `f64`.
    Optimal(A),
    /// The root cannot reach `unreachable`, which holds every such node in ascending
    /// order and is never empty.
    Infeasible { unreachable: Vec<NodeId> },
}

/// A minimum arborescence, up to rounding on `f64` as the
/// [module documentation](self#f64) says.
#[derive(Debug, Clone, PartialEq)]
pub struct Arborescence<C> {
    /// The chosen edges, in ascending id order.
    pub edges: Vec<EdgeId>,
    /// The total weight of `edges`, summed in that order.
    pub weight: C,
    /// The certificate that [`Instance::check_optimal`] takes. It proves `edges` minimum
    /// on `i64`, and on `f64` only as the [module documentation](self#f64) says.
    pub duals: Duals<C>,
}

/// An arborescence with its weight and no certificate, as in a list of the k cheapest.
#[derive(Debug, Clone, PartialEq)]
pub struct WeightedArborescence<C> {
    /// The arborescence's edges, in ascending id order.
    pub edges: Vec<EdgeId>,
    /// The total weight of `edges`, summed in that order.
    pub weight: C,
}

/// A laminar family of sets of nodes with a value each, offered as a certificate of a
/// minimum arborescence. The [module documentation](self#checking) says what it can prove.
///
/// Entry `v`, for `v` below the node count, is the set holding node `v` alone. Each later
/// entry is a contracted set: its members are the entries that name it as their `parent`,
/// and its nodes are the single nodes below it.
#[derive(Debug, Clone, PartialEq)]
pub struct Duals<C> {
    /// The sets, each after its members.
    pub sets: Vec<DualSet<C>>,
}

impl<C: Cost + Copy> Duals<C> {
    /// Returns what the sets pay an arc from `tail` to `head`: the total value of those that
    /// hold `head` and not `tail`. Every parent must have a higher id than its children.
    ///
    /// Two walks start at the two nodes. The one at the lower id cannot be at an ancestor of
    /// the other, so it moves up, and a walk leaving a top set goes past the end. They meet at
    /// the lowest set holding both, or past the end if there is none, and everything the
    /// walk from `head` left on the way holds `head` and not `tail`.
    fn paid(&self, tail: NodeId, head: NodeId) -> C {
        let parent = |set: usize| self.sets[set].parent.unwrap_or(self.sets.len());
        let (mut from, mut to) = (tail.index(), head.index());
        let mut total = C::ZERO;
        while from != to {
            if from < to {
                from = parent(from);
            } else {
                total = total.plus(self.sets[to].value);
                to = parent(to);
            }
        }
        total
    }
}

/// One set of [`Duals`].
#[derive(Debug, Clone, PartialEq)]
pub struct DualSet<C> {
    /// The position in [`Duals::sets`] of the contracted set that holds this set, if any.
    pub parent: Option<usize>,
    /// The credit on every arc entering the set. It is zero on the root, can have any
    /// sign on another single node and is never negative on a contracted set.
    pub value: C,
}

/// The reason an [`Instance`] could not be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArborescenceError {
    /// The slice does not have one weight per edge.
    WeightCount { edges: usize, weights: usize },
    /// The weight of this edge is NaN or negative infinity.
    InvalidWeight { edge: EdgeId },
    /// The graph has no node `root`.
    UnknownRoot { root: NodeId, nodes: u32 },
    /// Usable weights are too large for the arithmetic to stay clear of saturation, as
    /// the [module documentation](self#range) describes.
    Overflow,
}

impl Display for ArborescenceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WeightCount { edges, weights } => {
                write!(formatter, "the graph has {edges} edges but {weights} weights")
            }
            Self::InvalidWeight { edge } => write!(formatter, "edge {} has an invalid weight", edge.index()),
            Self::UnknownRoot { root, nodes } => {
                write!(formatter, "the graph has {nodes} nodes and no root {}", root.index())
            }
            Self::Overflow => write!(formatter, "the weights could overflow the cost type"),
        }
    }
}

impl Error for ArborescenceError {}
