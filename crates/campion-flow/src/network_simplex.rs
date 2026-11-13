//! Minimum-cost flow by the primal network simplex method.
//!
//! [`solve`] takes a [`Network`] with `i64` costs and returns its [`FlowOutcome`], with the
//! certificates of [successive shortest paths](crate::ssp): an optimal flow with node
//! potentials, a cut that proves the network infeasible, or a feasible flow and a negative
//! cycle of infinite edges that prove it unbounded. [The network's
//! checks](crate::network#certificates) confirm each one:
//!
//! ```
//! use campion_flow::network_simplex::solve;
//! use campion_flow::{Arc, FlowOutcome, Network};
//! use campion_graph::Digraph;
//!
//! // Node 0 sends 2 units to node 2, directly or more cheaply through node 1, whose
//! // arcs carry one unit each.
//! let graph = Digraph::from_edges(3, &[0, 1, 0], &[1, 2, 2])?;
//! let arcs = vec![
//!     Arc { lower: 0, capacity: 1, cost: 1 },
//!     Arc { lower: 0, capacity: 1, cost: 1 },
//!     Arc { lower: 0, capacity: 5, cost: 3 },
//! ];
//! let network = Network::new(graph, vec![2, 0, -2], arcs)?;
//!
//! let FlowOutcome::Optimal(optimal) = solve(&network) else { panic!("the network is feasible") };
//! assert_eq!(optimal.flows, [1, 1, 1]);
//! assert_eq!(network.check_optimal(&optimal), Ok(5));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Costs are `i64` only, so every step is exact and the solve returns no error: the
//! [range of the network](#range) already keeps its sums within `i64`. It runs to
//! completion, so it takes no limits, and it keeps no buffers between calls.
//!
//! # The algorithm
//!
//! The method keeps a spanning tree as its basis. Every edge outside the tree carries its
//! lower bound or its capacity, the tree edges carry what balances the supplies, and node
//! potentials π leave every tree edge a reduced cost of zero, c + π(u) − π(v) for an edge
//! from u to v of cost c. A pivot brings in an edge outside the tree whose reduced cost
//! shows that moving it away from its bound lowers the cost. It sends flow round the cycle
//! that the edge closes in the tree, until an edge of the cycle reaches a bound, and that
//! edge leaves the tree. A solve takes these steps:
//!
//! 1. It sends each edge's lower bound up front, as successive shortest paths does, so
//!    every flow starts at zero above its lower bound. It adds a root, node n, and an
//!    artificial edge of infinite capacity per node, which form the first tree. A node
//!    whose supply is at least zero sends it to the root along an edge of cost 0, and the
//!    root sends each demand along an edge of cost M = P + 1, for P = (n − 1)C, the most
//!    that a simple path can cost in magnitude, and C the largest magnitude of a cost.
//! 2. It pivots until no edge of the network is worth bringing in. Block Search chooses
//!    the entering edge: it scans the edges cyclically from where the last scan stopped,
//!    in blocks of max(⌊√m⌋, 10) edges for m edges, and as soon as a block ends with an
//!    eligible edge scanned, it takes the one whose reduced cost is the most negative in
//!    the direction it can move. The leaving edge is the last edge to block the flow,
//!    met going round the cycle in the direction of the flow from the cycle's node nearest
//!    the root. That keeps the tree strongly feasible: every node can send a positive
//!    amount to the root along its tree path. A degenerate pivot moves no flow, and the
//!    rule keeps such pivots from cycling. Artificial edges never come back in.
//! 3. If no artificial edge carries flow, the flow is optimal and the potentials prove
//!    it. Otherwise the network is infeasible. The nodes that no residual path of the
//!    network reaches from a node that still sends to the root form an
//!    [`InfeasibleCut`]: such a path to a node that the root still feeds would close,
//!    through the root, a residual cycle of cost at most P − M < 0, which an optimal tree
//!    rules out. So the cut holds every node that the root feeds, the edges into it are
//!    saturated and therefore finite, the edges out of it are at their lower bounds, and
//!    its net demand exceeds what can enter it.
//! 4. If a pivot finds a cycle on which the flow can grow without limit, the cycle has a
//!    negative cost and consists of infinite edges of the network: through the root, it
//!    would need an artificial edge into the root and one out of it, which cost M > P
//!    together, more than any path back can save. If no artificial edge carries flow, the
//!    flow is feasible and forms an [`UnboundedCycle`] with the cycle. Otherwise the solve
//!    switches to costs that count only the flow out of the root, at 1 a unit, and pivots
//!    on from the same tree, which cannot find another such cycle because no cost is
//!    negative. That ends with a feasible flow for the cycle, or with a cut as in step 3,
//!    whose argument holds with M = 1 and P = 0.
//!
//! The tree is kept as in LEMON: each node's parent, the edge to it and its direction,
//! a thread that lists the nodes in a preorder of the tree, its reverse, and each subtree's
//! size and last node in the thread. A pivot walks the cycle, moves the flow, re-hangs the
//! subtree that the leaving edge cuts off, and shifts the potentials of that subtree only.
//!
//! # Range
//!
//! The [range of the network](crate::network#range) keeps kC finite, for k the power of
//! two at or above 4n. A potential is 0 or M at a child of the root, plus the cost of a tree
//! path between nodes of the network, of at most n − 1 edges, so it lies in [−P, M + P].
//! A reduced cost then lies within C + 3P + 1 in magnitude, which is at most 4nC ≤ kC for
//! C ≥ 1, and within 1 for C = 0. The costs of step 4 keep every potential in [0, 1]. So no
//! sum of a solve leaves `i64`, and it uses plain arithmetic.
//!
//! Amounts stay within the network's 2B margin. After the shift every supply and
//! capacity is at most B in magnitude, the artificial edges carry at most B together, and
//! a basic flow carries at most 2B on any edge.
//!
//! # Attribution
//!
//! The extended network, the tree structure and its update, the leaving edge rule and
//! Block Search with its block size follow LEMON's `network_simplex.h`, under the Boost
//! Software License 1.0, whose notice is in the source of this module. LEMON's artificial
//! cost is close to `i64::MAX` / 2; this solve uses P + 1, which keeps it within the range.
//!
//! - G. B. Dantzig, Linear programming and extensions, Princeton University Press, 1963.
//! - W. H. Cunningham, A network simplex method, Mathematical Programming 11, 1976.
//! - M. D. Grigoriadis, An efficient implementation of the network simplex method,
//!   Mathematical Programming Study 26, 1986.
//! - R. K. Ahuja, T. L. Magnanti and J. B. Orlin, Network flows, Prentice Hall, 1993.
//! - Z. Király and P. Kovács, Efficient implementations of minimum-cost flow algorithms,
//!   [arXiv:1207.6381](https://arxiv.org/abs/1207.6381).

// This module and its submodule `pivot` are derived from LEMON's network_simplex.h, which
// carries this notice:
//
//   This file is a part of LEMON, a generic C++ optimization library.
//
//   Copyright (C) 2003-2013
//   Egervary Jeno Kombinatorikus Optimalizalasi Kutatocsoport
//   (Egervary Research Group on Combinatorial Optimization, EGRES).
//
//   Permission to use, modify and distribute this software is granted
//   provided that this copyright notice appears in all copies. For
//   precise terms see the accompanying LICENSE file.
//
//   This software is provided "AS IS" with no warranty of any kind,
//   express or implied, and with no claim as to its suitability for any
//   purpose.
//
// LEMON's LICENSE file is the Boost Software License:
//
//   Boost Software License - Version 1.0 - August 17th, 2003
//
//   Permission is hereby granted, free of charge, to any person or organization
//   obtaining a copy of the software and accompanying documentation covered by
//   this license (the "Software") to use, reproduce, display, distribute,
//   execute, and transmit the Software, and to prepare derivative works of the
//   Software, and to permit third-parties to whom the Software is furnished to
//   do so, all subject to the following:
//
//   The copyright notices in the Software and this entire statement, including
//   the above license grant, this restriction and the following disclaimer,
//   must be included in all copies of the Software, in whole or in part, and
//   all derivative works of the Software, unless such copies or derivative
//   works are solely in the form of machine-executable object code generated by
//   a source language processor.
//
//   THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
//   IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
//   FITNESS FOR A PARTICULAR PURPOSE, TITLE AND NON-INFRINGEMENT. IN NO EVENT
//   SHALL THE COPYRIGHT HOLDERS OR ANYONE DISTRIBUTING THE SOFTWARE BE LIABLE
//   FOR ANY DAMAGES OR OTHER LIABILITY, WHETHER IN CONTRACT, TORT OR OTHERWISE,
//   ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
//   DEALINGS IN THE SOFTWARE.

use std::iter::zip;

use campion_graph::{ArcId, NodeId};

use crate::network::{FlowOutcome, INFINITE_CAPACITY, InfeasibleCut, Network, OptimalFlow, UnboundedCycle};
use crate::ssp::path_cost_bound;

mod pivot;

use pivot::Block;

/// Finds a minimum-cost flow of `network`, or the certificate that it is infeasible or
/// unbounded, as [the module](self) describes.
pub fn solve(network: &Network<i64>) -> FlowOutcome<i64> {
    let mut simplex = Simplex::new(network);
    let cycle = match simplex.optimise() {
        Ending::Optimal => None,
        Ending::Unbounded { entering } => {
            let cycle = simplex.unbounded_cycle(entering);
            if simplex.carries_artificial_flow() {
                simplex.use_feasibility_costs();
                let ending = simplex.optimise();
                debug_assert_eq!(ending, Ending::Optimal, "no cost is negative");
            }
            Some(cycle)
        }
    };
    if simplex.carries_artificial_flow() {
        return FlowOutcome::Infeasible(simplex.infeasible_cut(network));
    }
    let flows = simplex.network_flows(network);
    match cycle {
        None => FlowOutcome::Optimal(OptimalFlow {
            flows,
            potentials: simplex.potentials[..simplex.root].to_vec(),
        }),
        Some(cycle) => FlowOutcome::Unbounded(UnboundedCycle { flows, cycle }),
    }
}

/// The parent of the root.
const NO_PARENT: usize = usize::MAX;

/// A solve in progress: the network extended by the root and the artificial edges, its
/// flow, and the spanning tree with its potentials.
///
/// Nodes 0 to n − 1 are the network's and node n is the root. Edges 0 to m − 1 are the
/// network's, in [`EdgeId`](campion_graph::EdgeId) order, and edge m + v is the artificial
/// edge of node v.
#[derive(Debug)]
struct Simplex {
    /// The number of edges of the network, which Block Search scans.
    network_edges: usize,
    root: usize,
    tails: Vec<usize>,
    heads: Vec<usize>,
    /// Each edge's capacity less its lower bound, or [`INFINITE_CAPACITY`].
    capacities: Vec<i64>,
    /// Each edge's cost under the current objective.
    costs: Vec<i64>,
    /// Each edge's flow less its lower bound.
    flows: Vec<i64>,
    states: Vec<EdgeState>,
    /// Each node's potential, which leaves every tree edge a reduced cost of zero.
    potentials: Vec<i64>,
    /// Each node's parent in the tree, or [`NO_PARENT`] for the root.
    parents: Vec<usize>,
    /// The tree edge between each node and its parent. The root's is unused.
    parent_edges: Vec<usize>,
    /// Which way each node's parent edge points. The root's is unused.
    directions: Vec<Direction>,
    /// The node after each one in a preorder of the tree, which goes round from the last
    /// node to the root. The nodes of a subtree follow one another, from its root to its
    /// end.
    threads: Vec<usize>,
    /// The node before each one in `threads`.
    reverse_threads: Vec<usize>,
    /// The number of nodes in each node's subtree, itself included.
    subtree_sizes: Vec<usize>,
    /// The last node of each node's subtree in `threads`.
    subtree_ends: Vec<usize>,
    /// The number of edges in a block of Block Search.
    block_size: usize,
    /// The edge where the next Block Search starts.
    next_scan: usize,
    /// The nodes whose successor in `threads` a tree update changed, whose reverse it
    /// sets last.
    relinked: Vec<usize>,
}

/// Where an edge's flow sits: at its lower bound, free in the tree, or at its capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EdgeState {
    Lower,
    Tree,
    Upper,
}

impl EdgeState {
    /// Returns the sign that makes an edge's reduced cost negative when bringing it into
    /// the tree lowers the cost: 1 at its lower bound, −1 at its capacity, and 0 in the
    /// tree, which never enters.
    fn sign(self) -> i64 {
        match self {
            Self::Lower => 1,
            Self::Tree => 0,
            Self::Upper => -1,
        }
    }
}

/// Which way a tree edge points, or flow moves along it: from a node up to its parent, or
/// down from the parent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    Up,
    Down,
}

impl Direction {
    /// Returns 1 up and −1 down.
    fn sign(self) -> i64 {
        match self {
            Self::Up => 1,
            Self::Down => -1,
        }
    }

    fn reversed(self) -> Self {
        match self {
            Self::Up => Self::Down,
            Self::Down => Self::Up,
        }
    }
}

/// How [`Simplex::optimise`] ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    /// No edge of the network is worth bringing in, so the tree is optimal for the current
    /// costs.
    Optimal,
    /// Bringing in `entering` closes a cycle on which the flow can grow without limit.
    Unbounded { entering: usize },
}

impl Simplex {
    /// Builds the extended network and its first tree, as step 1 of
    /// [the module](self#the-algorithm) describes.
    fn new(network: &Network<i64>) -> Self {
        let graph = network.graph();
        let nodes = graph.node_count() as usize;
        let edges = graph.edge_count() as usize;
        let mut simplex = Self {
            network_edges: edges,
            root: nodes,
            tails: Vec::with_capacity(edges + nodes),
            heads: Vec::with_capacity(edges + nodes),
            capacities: Vec::with_capacity(edges + nodes),
            costs: Vec::with_capacity(edges + nodes),
            flows: vec![0; edges],
            states: vec![EdgeState::Lower; edges],
            potentials: vec![0; nodes + 1],
            parents: Vec::with_capacity(nodes + 1),
            parent_edges: Vec::with_capacity(nodes + 1),
            directions: Vec::with_capacity(nodes + 1),
            threads: Vec::with_capacity(nodes + 1),
            reverse_threads: Vec::with_capacity(nodes + 1),
            subtree_sizes: Vec::with_capacity(nodes + 1),
            subtree_ends: Vec::with_capacity(nodes + 1),
            block_size: edges.isqrt().max(10),
            next_scan: 0,
            relinked: Vec::new(),
        };
        let mut supplies = network.supplies().to_vec();
        for (&[tail, head], arc) in zip(graph.edges(), network.arcs()) {
            simplex.tails.push(tail.index());
            simplex.heads.push(head.index());
            simplex.capacities.push(if arc.is_infinite() {
                INFINITE_CAPACITY
            } else {
                arc.capacity - arc.lower
            });
            simplex.costs.push(arc.cost);
            supplies[tail.index()] -= arc.lower;
            supplies[head.index()] += arc.lower;
        }
        simplex.plant_star(&supplies, path_cost_bound(network) + 1);
        simplex.recompute_potentials();
        simplex
    }

    /// Adds the artificial edges, which carry the shifted `supplies` to and from the root,
    /// the demands at `artificial_cost` a unit, and makes them the tree: a star round the
    /// root, threaded in node order after it.
    fn plant_star(&mut self, supplies: &[i64], artificial_cost: i64) {
        let root = self.root;
        for (node, &supply) in supplies.iter().enumerate() {
            let (tail, head, cost, direction) = if supply >= 0 {
                (node, root, 0, Direction::Up)
            } else {
                (root, node, artificial_cost, Direction::Down)
            };
            self.parent_edges.push(self.tails.len());
            self.tails.push(tail);
            self.heads.push(head);
            self.capacities.push(INFINITE_CAPACITY);
            self.costs.push(cost);
            self.flows.push(supply.abs());
            self.states.push(EdgeState::Tree);
            self.parents.push(root);
            self.directions.push(direction);
            self.subtree_sizes.push(1);
            self.subtree_ends.push(node);
        }
        self.parents.push(NO_PARENT);
        self.parent_edges.push(usize::MAX);
        self.directions.push(Direction::Up);
        self.subtree_sizes.push(root + 1);
        // The thread runs root, 0, 1, …, n − 1 and back to the root.
        let tree_nodes = root + 1;
        self.threads.extend((0..tree_nodes).map(|node| (node + 1) % tree_nodes));
        self.reverse_threads
            .extend((0..tree_nodes).map(|node| (node + root) % tree_nodes));
        self.subtree_ends.push(self.reverse_threads[root]);
    }

    /// Pivots until the tree is optimal for the current costs, or a cycle is unbounded, as
    /// step 2 of [the module](self#the-algorithm) describes.
    fn optimise(&mut self) -> Ending {
        while let Some(entering) = self.find_entering_edge() {
            let join = self.find_join(entering);
            match self.find_block(entering, join) {
                Block::Unlimited => return Ending::Unbounded { entering },
                Block::Entering { delta } => {
                    self.push_flow(entering, join, delta);
                    self.states[entering] = match self.states[entering] {
                        EdgeState::Lower => EdgeState::Upper,
                        _ => EdgeState::Lower,
                    };
                }
                Block::TreeEdge(exchange) => {
                    self.push_flow(entering, join, exchange.delta);
                    self.exchange(entering, join, &exchange);
                }
            }
        }
        Ending::Optimal
    }

    /// Returns whether an artificial edge carries flow, which leaves the flow of the
    /// network unbalanced.
    fn carries_artificial_flow(&self) -> bool {
        self.flows[self.network_edges..].iter().any(|&flow| flow > 0)
    }

    /// Replaces the costs with those of step 4 of [the module](self#the-algorithm): 1 on
    /// each artificial edge out of the root and 0 elsewhere, and fits the potentials to
    /// them.
    fn use_feasibility_costs(&mut self) {
        let root = self.root;
        for (edge, cost) in self.costs.iter_mut().enumerate() {
            *cost = i64::from(self.tails[edge] == root);
        }
        self.recompute_potentials();
    }

    /// Sets each potential from the root's, zero, along the thread, so that every tree edge
    /// has a reduced cost of zero.
    fn recompute_potentials(&mut self) {
        let root = self.root;
        self.potentials[root] = 0;
        let mut node = self.threads[root];
        while node != root {
            self.potentials[node] = self.potential_from_parent(node);
            node = self.threads[node];
        }
    }

    /// Returns the potential that gives `node`'s parent edge a reduced cost of zero, from
    /// its parent's potential.
    fn potential_from_parent(&self, node: usize) -> i64 {
        let edge = self.parent_edges[node];
        self.potentials[self.parents[node]] - self.directions[node].sign() * self.costs[edge]
    }

    /// Returns each edge's flow in `network`, with its lower bound added back.
    fn network_flows(&self, network: &Network<i64>) -> Vec<i64> {
        zip(&self.flows, network.arcs())
            .map(|(flow, arc)| flow + arc.lower)
            .collect()
    }

    /// Returns the cut of step 3 of [the module](self#the-algorithm): the nodes that no
    /// residual path of `network` reaches from a node that still sends to the root.
    fn infeasible_cut(&self, network: &Network<i64>) -> InfeasibleCut {
        let graph = network.graph();
        let mut queue: Vec<NodeId> = (0..self.root)
            .filter(|&node| self.sends_to_root(node))
            .map(|node| NodeId::new(node as u32))
            .collect();
        let mut reached = vec![false; self.root];
        for node in &queue {
            reached[node.index()] = true;
        }
        let mut next = 0;
        while let Some(&node) = queue.get(next) {
            next += 1;
            for &arc in graph.all_arcs(node) {
                let head = graph.head(arc);
                if !reached[head.index()] && self.is_residual(arc) {
                    reached[head.index()] = true;
                    queue.push(head);
                }
            }
        }
        InfeasibleCut {
            inside: reached.iter().map(|&is_reached| !is_reached).collect(),
        }
    }

    /// Returns whether `node`'s artificial edge carries flow to the root.
    fn sends_to_root(&self, node: usize) -> bool {
        let edge = self.network_edges + node;
        self.tails[edge] == node && self.flows[edge] > 0
    }

    /// Returns whether `arc`, of an edge of the network, can carry more flow.
    fn is_residual(&self, arc: ArcId) -> bool {
        let edge = arc.edge().index();
        if arc.is_forward() {
            self.capacities[edge] == INFINITE_CAPACITY || self.flows[edge] < self.capacities[edge]
        } else {
            self.flows[edge] > 0
        }
    }
}
