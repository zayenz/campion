//! Reductions for maximum independent set and minimum vertex cover: rules that settle part
//! of an optimum in polynomial time and leave a smaller graph, the kernel, to an exact
//! search.
//!
//! [`reduce`] turns a graph into a [`Kernel`]: the reduced graph, and a record of the
//! steps that [lift](Kernel::lift) an independent set of the reduced graph back to one of
//! the input. A maximum independent set of the reduced graph lifts to a maximum
//! independent set of the input, and the input nodes outside it are a minimum vertex
//! cover.
//!
//! ```
//! use campion_clique::kernel::reduce;
//! use campion_graph::{Graph, NodeId};
//!
//! // A triangle 0, 1, 2 with a pendant node 3 on node 2, and a separate triangular prism:
//! // the triangles 4, 5, 6 and 7, 8, 9 joined by the edges 4-7, 5-8 and 6-9.
//! let graph = Graph::from_edges(
//!     10,
//!     &[0, 1, 2, 2, 4, 5, 6, 7, 8, 9, 4, 5, 6],
//!     &[1, 2, 0, 3, 5, 6, 4, 8, 9, 7, 7, 8, 9],
//! )?;
//! let nodes = |ids: &[u32]| ids.iter().copied().map(NodeId::new).collect::<Vec<_>>();
//!
//! let kernel = reduce(&graph);
//!
//! // The rules settle nodes 0 to 3 and leave the prism, as nodes 0 to 5.
//! assert_eq!(kernel.graph().node_count(), 6);
//! assert_eq!(kernel.lift_gain(), 2);
//! // The prism's nodes 4 and 8 are a maximum independent set of it.
//! assert_eq!(kernel.lift(&nodes(&[0, 4])), nodes(&[0, 3, 4, 8]));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Self-loops and parallel edges are inert, as in the [model](crate::model).
//!
//! # Steps and the lift
//!
//! The rules work on a residual graph, which starts as the input and shrinks. Each rule
//! is one of three kinds of step:
//!
//! - **Take** a node into the independent set and remove it and its neighbours, which go
//!   to the cover.
//! - **Cover** a node: remove it, as some maximum independent set avoids it. Any
//!   independent set of the smaller graph is one of the larger, so a cover step needs no
//!   lift.
//! - **Fold** an independent set S of nodes whose neighbours N(S) are independent and
//!   number one more than S: remove S and N(S), and add a merged node adjacent to every
//!   neighbour of N(S) outside S. A maximum independent set of the larger graph can
//!   always be chosen to hold all of S or all of N(S), and one of the smaller graph
//!   holding the merged node or not corresponds to the two. Each fold adds |S| to the
//!   independence number.
//!
//! [`Kernel::lift`] replays the steps backwards over a set of residual nodes. A take adds
//! its node. A fold puts N(S) in place of the merged node if the set holds it, and
//! otherwise adds S. Each replayed step turns an independent set of the graph after it
//! into one of the graph before it, whether or not the set is maximum, so lifting a
//! partial solution gives an independent set too:
//!
//! - a take adds a node whose neighbours were removed by that step, and nothing later in
//!   the replay adds those neighbours back;
//! - a fold that adds N(S) removes the merged node, so the set holds no neighbour of
//!   N(S) outside S, and N(S) is independent;
//! - a fold that adds S has removed the nodes of N(S), the only neighbours of S, and S is
//!   independent.
//!
//! # The rules
//!
//! [`Rule`] names each rule, so that [`reduce_with`] can apply some of them alone.
//!
//! - **Degree.** A node whose neighbours form a clique, a simplicial node, belongs to
//!   some maximum independent set: any such set holds at most one node of that clique,
//!   and swapping it for the simplicial node keeps the set independent. The rule takes
//!   nodes of degree 0, nodes of degree 1, and nodes of degree 2 whose neighbours are
//!   adjacent.
//! - **Fold.** A node v of degree 2 whose neighbours u and w are not adjacent is folded
//!   with S = {v} and N(S) = {u, w}: a maximum independent set that holds exactly one of
//!   u and w can swap it for v, and one that holds neither can add v.
//! - **Domination.** A node v dominates its neighbour u if every neighbour of v is u or a
//!   neighbour of u. Swapping u for v keeps an independent set independent, so some
//!   maximum independent set avoids u, and the rule covers u. It covers one node at a
//!   time, so that of two adjacent nodes with equal closed neighbourhoods it covers only
//!   one.
//! - **Twin.** Two nodes u and v of degree 3 with the same neighbours a, b and c are
//!   twins. If an edge joins two of a, b and c, a maximum independent set holds at most
//!   two of them and can swap those for u and v, so the rule takes u and v. Otherwise it
//!   folds S = {u, v} with N(S) = {a, b, c}.
//! - **Nemhauser-Trotter.** The linear relaxation of vertex cover gives each node a
//!   value x between 0 and 1, with x(u) + x(v) at least 1 on every edge. It has an
//!   optimum of values 0, 1/2 and 1, and by Nemhauser and Trotter's persistency theorem
//!   some minimum vertex cover holds every node of value 1 and no node of value 0. The
//!   rule takes the nodes of value 0, whose neighbours all have value 1, and covers the
//!   nodes of value 1. An odd cycle, for instance, keeps every node at 1/2.
//!
//! The Nemhauser-Trotter rule finds its optimum through the bipartite double cover, which
//! has a left and a right copy of each node and joins the left copy of each end of an
//! edge to the right copy of the other. Half the size of a minimum vertex cover of the
//! double cover is the relaxation's optimum, so the number of copies of a node in that
//! cover is twice its value. The cover is the König cover of the maximum matching of
//! [`maximum_bipartite_matching`].
//!
//! [`reduce_with`] applies the degree, fold and twin rules to nodes of degree at most 3
//! and the domination rule to every node, the cheap rules first, looking again at a node
//! only when its neighbourhood changes. Once none of them applies, it runs the
//! Nemhauser-Trotter rule over the whole residual graph, and repeats until that rule
//! settles nothing. Nodes are visited in a fixed order, so the kernel is deterministic.
//!
//! The double cover has twice the residual nodes and edges, so the kernel panics on a
//! graph whose double cover a [`Graph`] cannot hold, of 2³¹ nodes or 2³⁰ edges and more.
//!
//! # Sources
//!
//! - G. L. Nemhauser and L. E. Trotter, Vertex packings: structural properties and
//!   algorithms, Mathematical Programming 8, 1975.
//! - T. Akiba and Y. Iwata, Branch-and-reduce exponential/FPT algorithms in practice: a
//!   case study of vertex cover, Theoretical Computer Science 609, 2016. Section 3 gives
//!   the degree, folding, domination and twin rules and the LP kernel by bipartite
//!   matching.

use campion_graph::matching::{BipartiteMatching, maximum_bipartite_matching};
use campion_graph::{Graph, NodeId, Sides, SimpleGraph};

/// A reduction rule, as the [module](self#the-rules) describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// Take nodes of degree 0 or 1, and nodes of degree 2 in a triangle.
    Degree,
    /// Fold nodes of degree 2 whose neighbours are not adjacent.
    Fold,
    /// Cover a node that a neighbour dominates.
    Domination,
    /// Take or fold two nodes of degree 3 with the same neighbours.
    Twin,
    /// Take and cover the nodes that an optimum of the vertex cover relaxation sets to 0
    /// and 1.
    NemhauserTrotter,
}

impl Rule {
    /// Every rule, which [`reduce`] applies.
    pub const ALL: [Rule; 5] = [
        Rule::Degree,
        Rule::Fold,
        Rule::Domination,
        Rule::Twin,
        Rule::NemhauserTrotter,
    ];
}

/// The graph that the rules leave, and the steps that lift its independent sets to the
/// input graph.
#[derive(Debug, Clone)]
pub struct Kernel {
    graph: Graph,
    lift: Lift,
}

impl Kernel {
    /// Returns the reduced graph. Its nodes are numbered from 0, independently of the
    /// input's, and it has no self-loops or parallel edges.
    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    /// Returns how much larger a maximum independent set of the input is than one of
    /// [`graph`](Self::graph), which is how many nodes [`lift`](Self::lift) adds.
    pub fn lift_gain(&self) -> usize {
        self.lift.gain
    }

    /// Returns the independent set of the input that the distinct nodes `set`, an
    /// independent set of [`graph`](Self::graph), lift to, in ascending order. It has
    /// [`lift_gain`](Self::lift_gain) more nodes than `set`, so a maximum `set` lifts to a
    /// maximum independent set of the input.
    ///
    /// # Panics
    ///
    /// Panics if a node of `set` is not a node of [`graph`](Self::graph).
    pub fn lift(&self, set: &[NodeId]) -> Vec<NodeId> {
        self.lift.apply(set)
    }

    /// Splits the kernel into its graph and its lift, so that a search can drop the graph
    /// and keep the lift.
    pub(crate) fn into_parts(self) -> (Graph, Lift) {
        (self.graph, self.lift)
    }
}

/// The steps that lift an independent set of a kernel's graph to one of the input graph.
#[derive(Debug, Clone)]
pub(crate) struct Lift {
    /// Per node of the kernel's graph, its residual node.
    residual_nodes: Vec<NodeId>,
    /// The number of residual nodes, input and merged.
    residual_node_count: usize,
    input_node_count: u32,
    steps: Vec<Step>,
    gain: usize,
}

impl Lift {
    /// Returns how many nodes [`apply`](Self::apply) adds to a set.
    pub(crate) fn gain(&self) -> usize {
        self.gain
    }

    /// Returns the lift of `set`, as [`Kernel::lift`] does.
    pub(crate) fn apply(&self, set: &[NodeId]) -> Vec<NodeId> {
        let mut is_member = vec![false; self.residual_node_count];
        for node in set {
            is_member[self.residual_nodes[node.index()].index()] = true;
        }
        for step in self.steps.iter().rev() {
            match step {
                Step::Take(node) => is_member[node.index()] = true,
                Step::Fold {
                    folded,
                    neighbours,
                    merged,
                } => {
                    let lifted = if is_member[merged.index()] { neighbours } else { folded };
                    for node in lifted {
                        is_member[node.index()] = true;
                    }
                }
            }
        }
        (0..self.input_node_count)
            .map(NodeId::new)
            .filter(|node| is_member[node.index()])
            .collect()
    }
}

/// Applies every rule to `graph`, as [`reduce_with`] does.
pub fn reduce(graph: &Graph) -> Kernel {
    reduce_with(graph, &Rule::ALL)
}

/// Applies `rules` to `graph` until none of them applies, as the
/// [module](self#the-rules) describes.
pub fn reduce_with(graph: &Graph, rules: &[Rule]) -> Kernel {
    let mut residual = Residual::new(graph, rules);
    loop {
        residual.apply_local_rules();
        if !(residual.applies(Rule::NemhauserTrotter) && residual.apply_nemhauser_trotter()) {
            break;
        }
    }
    residual.into_kernel(graph.node_count())
}

/// Returns the bipartite double cover of the graph of `node_count` nodes whose arcs are
/// `arcs`, each edge given once from each end, with a maximum matching of it. The left
/// copy of node i is node i of the double cover and its right copy node `node_count` + i,
/// and an arc from u to v joins the left copy of u to the right copy of v.
pub(crate) fn match_double_cover(
    node_count: u32,
    arcs: impl Iterator<Item = (u32, u32)>,
) -> (Graph, BipartiteMatching) {
    let (sources, targets): (Vec<u32>, Vec<u32>) = arcs.map(|(tail, head)| (tail, node_count + head)).unzip();
    let copy_count = node_count
        .checked_mul(2)
        .expect("the double cover has fewer than 2³² nodes");
    let double_cover =
        Graph::from_edges(copy_count, &sources, &targets).expect("the double cover fits within a Graph's limits");
    let is_right = (0..copy_count).map(|copy| copy >= node_count).collect();
    let sides = Sides::new(&double_cover, is_right).expect("every edge joins a left copy to a right copy");
    let matching =
        maximum_bipartite_matching(&double_cover, &sides).expect("the sides were checked against the double cover");
    (double_cover, matching)
}

/// A step of the reduction that [`Kernel::lift`] replays, over residual nodes.
#[derive(Debug, Clone)]
enum Step {
    /// The node is in the independent set, and its neighbours were removed with it.
    Take(NodeId),
    /// `folded` and its neighbours `neighbours`, each independent and in ascending order,
    /// were replaced by `merged`.
    Fold {
        folded: Vec<NodeId>,
        neighbours: Vec<NodeId>,
        merged: NodeId,
    },
}

/// The graph that the rules are reducing, with the steps so far.
///
/// Residual node `i` is input node `i` for every input node, and merged nodes follow.
/// Removed nodes stay in the lists of their neighbours, so only `degrees` counts the live
/// neighbours of a node, and [`live_neighbours`](Self::live_neighbours) filters out the
/// others.
struct Residual {
    rules: Vec<Rule>,
    /// Per residual node, its neighbours in ascending order, among them removed nodes.
    /// A removed node's own list is emptied.
    adjacency: Vec<Vec<NodeId>>,
    is_live: Vec<bool>,
    /// Per residual node, its number of live neighbours.
    degrees: Vec<u32>,
    steps: Vec<Step>,
    lift_gain: usize,
    /// The nodes of degree at most [`MAX_LOW_DEGREE`] that the degree, fold and twin rules
    /// have not looked at since their neighbourhood last changed.
    low_degree_pending: Worklist,
    /// The nodes that the domination rule has not looked at since their neighbourhood last
    /// changed.
    domination_pending: Worklist,
}

/// The largest degree that the degree, fold and twin rules look at.
const MAX_LOW_DEGREE: u32 = 3;

impl Residual {
    fn new(graph: &Graph, rules: &[Rule]) -> Self {
        let graph = SimpleGraph::new(graph);
        let node_count = graph.node_count();
        let nodes = (0..node_count).map(NodeId::new);
        let mut residual = Self {
            rules: rules.to_vec(),
            adjacency: nodes.clone().map(|node| graph.neighbours(node).to_vec()).collect(),
            is_live: vec![true; node_count as usize],
            degrees: nodes.clone().map(|node| graph.degree(node)).collect(),
            steps: Vec::new(),
            lift_gain: 0,
            low_degree_pending: Worklist::default(),
            domination_pending: Worklist::default(),
        };
        // The worklists are stacks, so pushing in descending order looks at ascending ids
        // first.
        for node in nodes.rev() {
            residual.queue(node);
        }
        residual
    }

    fn applies(&self, rule: Rule) -> bool {
        self.rules.contains(&rule)
    }

    /// Applies the degree, fold, twin and domination rules until none applies, emptying
    /// both worklists. Every node waiting for the cheap rules goes before any domination
    /// check.
    fn apply_local_rules(&mut self) {
        loop {
            if let Some(node) = self.low_degree_pending.pop() {
                if self.is_live[node.index()] {
                    self.apply_low_degree_rules(node);
                }
            } else if let Some(node) = self.domination_pending.pop() {
                if self.is_live[node.index()] {
                    self.apply_domination(node);
                }
            } else {
                return;
            }
        }
    }

    /// Applies the first of the degree, fold and twin rules that applies to the live
    /// `node`, if any.
    fn apply_low_degree_rules(&mut self, node: NodeId) {
        let neighbours: Vec<NodeId> = self.live_neighbours(node).collect();
        match neighbours[..] {
            [] | [_] if self.applies(Rule::Degree) => self.take(node),
            [first, second] => {
                let is_triangle = self.is_adjacent(first, second);
                if is_triangle && self.applies(Rule::Degree) {
                    self.take(node);
                } else if !is_triangle && self.applies(Rule::Fold) {
                    self.fold(vec![node], neighbours);
                }
            }
            [_, _, _] if self.applies(Rule::Twin) => {
                if let Some(twin) = self.twin(node, &neighbours) {
                    self.apply_twin(node, twin, neighbours);
                }
            }
            _ => {}
        }
    }

    /// Returns another node whose live neighbours are exactly `neighbours`, the live
    /// neighbours of `node`, if any.
    fn twin(&self, node: NodeId, neighbours: &[NodeId]) -> Option<NodeId> {
        let &pivot = neighbours
            .iter()
            .min_by_key(|neighbour| self.degrees[neighbour.index()])?;
        self.live_neighbours(pivot).find(|&other| {
            other != node
                && self.degrees[other.index()] == self.degrees[node.index()]
                && self.live_neighbours(other).eq(neighbours.iter().copied())
        })
    }

    /// Takes the twins `node` and `twin` if an edge joins two of their `neighbours`, and
    /// folds them otherwise.
    fn apply_twin(&mut self, node: NodeId, twin: NodeId, neighbours: Vec<NodeId>) {
        let has_edge = neighbours.iter().enumerate().any(|(index, &first)| {
            neighbours[index + 1..]
                .iter()
                .any(|&second| self.is_adjacent(first, second))
        });
        if has_edge {
            self.take(node);
            self.take(twin);
        } else {
            self.fold(vec![node.min(twin), node.max(twin)], neighbours);
        }
    }

    /// Covers a neighbour of the live `node` that `node` dominates, if any.
    fn apply_domination(&mut self, node: NodeId) {
        let dominated = self.live_neighbours(node).find(|&neighbour| {
            self.degrees[neighbour.index()] >= self.degrees[node.index()]
                && self
                    .live_neighbours(node)
                    .all(|other| other == neighbour || self.is_adjacent(other, neighbour))
        });
        if let Some(dominated) = dominated {
            self.remove(dominated);
        }
    }

    /// Takes the live nodes that a Nemhauser-Trotter optimum sets to 0 and covers those it
    /// sets to 1. Returns whether it settled any.
    fn apply_nemhauser_trotter(&mut self) -> bool {
        let live = self.live_nodes();
        let doubled_values = self.doubled_relaxation(&live);
        let mut has_settled = false;
        // A node of value 0 has only neighbours of value 1, so taking one removes no other
        // node of value 0.
        for (&node, &doubled) in live.iter().zip(&doubled_values) {
            if doubled == 0 {
                self.take(node);
                has_settled = true;
            }
        }
        for (&node, &doubled) in live.iter().zip(&doubled_values) {
            if doubled == 2 && self.is_live[node.index()] {
                self.remove(node);
                has_settled = true;
            }
        }
        has_settled
    }

    /// Returns, for each node of `live`, twice its value in a half-integral optimum of
    /// the vertex cover relaxation on the residual graph: the number of its copies in a
    /// minimum vertex cover of the bipartite double cover.
    fn doubled_relaxation(&self, live: &[NodeId]) -> Vec<u8> {
        let count = u32::try_from(live.len()).expect("live nodes are fewer than residual ids");
        let positions = &self.positions(live);
        // Each edge appears from both its ends, so both its arcs are added.
        let arcs = (0..).zip(live).flat_map(|(position, &node)| {
            self.live_neighbours(node)
                .map(move |neighbour| (position, positions[neighbour.index()]))
        });
        let (_, matching) = match_double_cover(count, arcs);

        let mut doubled_values = vec![0; live.len()];
        for copy in matching.cover {
            doubled_values[copy.index() % live.len()] += 1;
        }
        doubled_values
    }

    /// Takes the live `node` into the independent set and removes it and its neighbours.
    fn take(&mut self, node: NodeId) {
        let neighbours: Vec<NodeId> = self.live_neighbours(node).collect();
        self.steps.push(Step::Take(node));
        self.lift_gain += 1;
        self.remove(node);
        for neighbour in neighbours {
            self.remove(neighbour);
        }
    }

    /// Replaces the live `folded` and `neighbours`, each independent and in ascending
    /// order, by a merged node adjacent to every neighbour of `neighbours` outside
    /// `folded`. `neighbours` must be all the neighbours of `folded`, one more than them.
    fn fold(&mut self, folded: Vec<NodeId>, neighbours: Vec<NodeId>) {
        let merged = NodeId::new(
            u32::try_from(self.adjacency.len())
                .expect("each fold removes at least three nodes, so a graph below 2³¹ nodes has fewer than 2³² ids"),
        );
        let mut merged_neighbours: Vec<NodeId> = neighbours
            .iter()
            .flat_map(|&neighbour| self.live_neighbours(neighbour))
            .filter(|other| !folded.contains(other))
            .collect();
        merged_neighbours.sort_unstable();
        merged_neighbours.dedup();
        for &node in folded.iter().chain(&neighbours) {
            self.remove(node);
        }

        // The merged node has the largest id, so pushing it keeps each list sorted.
        for &other in &merged_neighbours {
            self.adjacency[other.index()].push(merged);
            self.degrees[other.index()] += 1;
        }
        self.degrees.push(merged_neighbours.len() as u32);
        self.adjacency.push(merged_neighbours);
        self.is_live.push(true);
        self.queue(merged);

        self.lift_gain += folded.len();
        self.steps.push(Step::Fold {
            folded,
            neighbours,
            merged,
        });
    }

    /// Removes the live `node` from the residual graph, and queues its neighbours for
    /// another look.
    fn remove(&mut self, node: NodeId) {
        self.is_live[node.index()] = false;
        for neighbour in std::mem::take(&mut self.adjacency[node.index()]) {
            if !self.is_live[neighbour.index()] {
                continue;
            }
            self.degrees[neighbour.index()] -= 1;
            self.drop_removed_neighbours(neighbour);
            self.queue(neighbour);
        }
    }

    /// Drops the removed nodes from the list of `node` once they outnumber the live ones,
    /// so that each list stays within a constant factor of the live degree.
    fn drop_removed_neighbours(&mut self, node: NodeId) {
        let neighbours = &mut self.adjacency[node.index()];
        if neighbours.len() > 2 * self.degrees[node.index()] as usize + 4 {
            let is_live = &self.is_live;
            neighbours.retain(|neighbour| is_live[neighbour.index()]);
        }
    }

    /// Queues the live `node`, whose neighbourhood is new or has changed, for the rules
    /// that may now apply to it.
    fn queue(&mut self, node: NodeId) {
        let has_low_degree_rule = [Rule::Degree, Rule::Fold, Rule::Twin]
            .into_iter()
            .any(|rule| self.applies(rule));
        if has_low_degree_rule && self.degrees[node.index()] <= MAX_LOW_DEGREE {
            self.low_degree_pending.push(node);
        }
        if self.applies(Rule::Domination) {
            self.domination_pending.push(node);
        }
    }

    /// Returns whether the live nodes `first` and `second` are adjacent.
    fn is_adjacent(&self, first: NodeId, second: NodeId) -> bool {
        self.adjacency[first.index()].binary_search(&second).is_ok()
    }

    fn live_nodes(&self) -> Vec<NodeId> {
        (0..self.is_live.len() as u32)
            .map(NodeId::new)
            .filter(|node| self.is_live[node.index()])
            .collect()
    }

    /// Returns the live neighbours of `node`, in ascending order.
    fn live_neighbours(&self, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.adjacency[node.index()]
            .iter()
            .copied()
            .filter(|neighbour| self.is_live[neighbour.index()])
    }

    /// Returns, per residual node, its position in `nodes`, or `u32::MAX` outside them.
    fn positions(&self, nodes: &[NodeId]) -> Vec<u32> {
        let mut positions = vec![u32::MAX; self.is_live.len()];
        for (position, &node) in (0..).zip(nodes) {
            positions[node.index()] = position;
        }
        positions
    }

    /// Returns the kernel of the live nodes, numbered in ascending order.
    fn into_kernel(self, input_node_count: u32) -> Kernel {
        let live = self.live_nodes();
        let positions = self.positions(&live);
        let (mut sources, mut targets) = (Vec::new(), Vec::new());
        for (position, &node) in (0..).zip(&live) {
            for neighbour in self.live_neighbours(node).filter(|&neighbour| neighbour > node) {
                sources.push(position);
                targets.push(positions[neighbour.index()]);
            }
        }
        let node_count = u32::try_from(live.len()).expect("live nodes are fewer than residual ids");
        let graph = Graph::from_edges(node_count, &sources, &targets)
            .expect("the kernel has no more edges than the input graph");
        Kernel {
            graph,
            lift: Lift {
                residual_nodes: live,
                residual_node_count: self.is_live.len(),
                input_node_count,
                steps: self.steps,
                gain: self.lift_gain,
            },
        }
    }
}

/// A stack of nodes waiting for a rule, each at most once.
#[derive(Default)]
struct Worklist {
    nodes: Vec<NodeId>,
    is_queued: Vec<bool>,
}

impl Worklist {
    fn push(&mut self, node: NodeId) {
        if node.index() >= self.is_queued.len() {
            self.is_queued.resize(node.index() + 1, false);
        }
        if !self.is_queued[node.index()] {
            self.is_queued[node.index()] = true;
            self.nodes.push(node);
        }
    }

    fn pop(&mut self) -> Option<NodeId> {
        let node = self.nodes.pop()?;
        self.is_queued[node.index()] = false;
        Some(node)
    }
}
