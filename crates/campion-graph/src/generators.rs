//! Seeded graph and weight generators, shared by tests and benchmarks.
//!
//! The same parameters and seed give the same output on every platform and in
//! every release, edge ids included, so benchmark manifests can pin it by
//! checksum. The generators draw from `campion-random`'s seeded generator,
//! compute in fixed-width integers and use no hashing.
//!
//! Every graph here is simple, with no self-loops and no parallel edges, except
//! [`cycle`] of one or two nodes, [`rooted_gnm`], which can have parallel edges, and
//! [`random_walk`] and [`directed_random_walk`], which can have both.
//! [`grid_network`] and [`grid_digraph`] have antiparallel arcs, an arc each way between
//! two nodes, but no parallel ones. A
//! request that no graph can satisfy is a
//! [`GeneratorError`]. Zero nodes give an empty graph, except for [`k_tree`],
//! [`partial_k_tree`], [`series_parallel`], [`barabasi_albert`] and
//! [`planar_triangulation`], which need more.
//!
//! [`k_tree`], [`partial_k_tree`], [`random_chordal`] and [`series_parallel`] give
//! graphs of known treewidth, as oracles for elimination orders and tree
//! decompositions. [`planar_triangulation`] gives planar graphs with as many edges as a
//! simple planar graph can have. [`random_walk`] and [`directed_random_walk`] give graphs
//! with a known Euler trail. [`planted_two_sat`] gives satisfiable 2-SAT formulas with an
//! assignment that satisfies them, and [`planted_circulation`] feasible circulation
//! instances with a flow that meets them. [`petersen`], [`heawood`] and the five Platonic
//! graphs from [`tetrahedron`] to [`icosahedron`] are fixed, as small cases with known
//! invariants.
//!
//! ```
//! use campion_graph::generators::{fill_weights, gnm};
//!
//! let graph = gnm(6, 8, 42)?;
//! assert_eq!(graph.edge_count(), 8);
//! assert_eq!(graph, gnm(6, 8, 42)?);
//!
//! let mut weights = vec![0; graph.edge_count() as usize];
//! fill_weights(&mut weights, 1..=100, 43)?;
//! assert!(weights.iter().all(|weight| (1..=100).contains(weight)));
//! # Ok::<(), campion_graph::generators::GeneratorError>(())
//! ```

use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::ops::RangeInclusive;

use campion_random::SplitMix64;

use crate::builder::MAX_EDGES;
use crate::circulation;
use crate::two_sat::{self, Formula, FormulaError, Literal};
use crate::{Digraph, Graph, NodeId, Sides};

const EDGE_LIMIT: u64 = MAX_EDGES as u64;

/// Generates a path through the nodes in id order.
pub fn path(nodes: u32) -> Result<Graph, GeneratorError> {
    check_edge_count(u64::from(nodes.saturating_sub(1)), EDGE_LIMIT)?;
    let ends = (1..nodes).map(|node| edge(node - 1, node)).collect();
    Ok(Graph::from_ends(nodes, ends))
}

/// Generates a cycle through the nodes in id order, with one edge per node.
///
/// One node has a self-loop and two nodes have two parallel edges, which keeps
/// that count and gives every node degree two.
pub fn cycle(nodes: u32) -> Result<Graph, GeneratorError> {
    check_edge_count(u64::from(nodes), EDGE_LIMIT)?;
    let ends = (0..nodes).map(|node| edge(node, (node + 1) % nodes)).collect();
    Ok(Graph::from_ends(nodes, ends))
}

/// Generates a star with node 0 at its centre.
pub fn star(nodes: u32) -> Result<Graph, GeneratorError> {
    check_edge_count(u64::from(nodes.saturating_sub(1)), EDGE_LIMIT)?;
    let ends = (1..nodes).map(|leaf| edge(0, leaf)).collect();
    Ok(Graph::from_ends(nodes, ends))
}

/// Generates a complete graph, with its edges in order of their first and then
/// their second end.
pub fn complete(nodes: u32) -> Result<Graph, GeneratorError> {
    check_edge_count(unordered_pair_count(nodes), EDGE_LIMIT)?;
    Ok(Graph::from_ends(nodes, clique_ends(nodes)))
}

/// Generates a grid, with its nodes numbered row by row. Each node joins the
/// one to its right and the one below it, in that order. A grid with no rows
/// or no columns has no nodes.
pub fn grid(rows: u32, columns: u32) -> Result<Graph, GeneratorError> {
    let (wide_rows, wide_columns) = (u64::from(rows), u64::from(columns));
    let requested = wide_rows * wide_columns;
    let nodes = u32::try_from(requested).map_err(|_| GeneratorError::TooManyNodes { requested })?;
    let horizontal_edges = wide_rows * wide_columns.saturating_sub(1);
    let vertical_edges = wide_columns * wide_rows.saturating_sub(1);
    check_edge_count(horizontal_edges + vertical_edges, EDGE_LIMIT)?;

    let mut ends = Vec::with_capacity((horizontal_edges + vertical_edges) as usize);
    for node in 0..nodes {
        let (row, column) = (node / columns, node % columns);
        if column + 1 < columns {
            ends.push(edge(node, node + 1));
        }
        if row + 1 < rows {
            ends.push(edge(node, node + columns));
        }
    }
    Ok(Graph::from_ends(nodes, ends))
}

/// Generates a grid whose edges run both ways, the road-like shape on which each
/// direction of a street can have its own weight.
///
/// The nodes are numbered row by row, as in [`grid`]. For each edge of [`grid`], in its
/// order, the arc from its first end to its second comes first and the arc back next.
/// So edge `2e` runs as edge `e` of the grid and edge `2e + 1` the other way. A grid
/// with no rows or no columns has no nodes.
///
/// Returns the errors of [`grid`], with twice its edges counted against the limit.
pub fn grid_digraph(rows: u32, columns: u32) -> Result<Digraph, GeneratorError> {
    let (wide_rows, wide_columns) = (u64::from(rows), u64::from(columns));
    let requested = wide_rows * wide_columns;
    u32::try_from(requested).map_err(|_| GeneratorError::TooManyNodes { requested })?;
    let grid_edges = wide_rows * wide_columns.saturating_sub(1) + wide_columns * wide_rows.saturating_sub(1);
    check_edge_count(2 * grid_edges, EDGE_LIMIT)?;

    let grid = grid(rows, columns)?;
    let ends = grid
        .edges()
        .iter()
        .flat_map(|&[first, second]| [[first, second], [second, first]])
        .collect();
    Ok(Digraph::from_ends(grid.node_count(), ends))
}

/// Generates a directed grid between two terminals, the shape that makes a maximum
/// flow search undo earlier pushes.
///
/// The nodes of the grid are numbered row by row. Node `rows * columns` is the source
/// and the next node the sink. Row by row, each node has an edge to the node on its
/// right, then an edge to the node below it and one back from that node. No edge runs
/// left, because an opposite edge would let a search recover without undoing
/// anything. Then come the source's edges to the first column, and the last column's
/// edges to the sink, so the terminals' edges are the last `2 * rows`. A grid with no
/// rows or no columns has only the two terminals.
///
/// Returns [`GeneratorError::TooManyNodes`] if the nodes exceed a `u32`.
pub fn grid_network(rows: u32, columns: u32) -> Result<Digraph, GeneratorError> {
    let (wide_rows, wide_columns) = (u64::from(rows), u64::from(columns));
    let requested = wide_rows * wide_columns + 2;
    let nodes = u32::try_from(requested).map_err(|_| GeneratorError::TooManyNodes { requested })?;
    let cells = nodes - 2;
    let horizontal_edges = wide_rows * wide_columns.saturating_sub(1);
    let vertical_edges = 2 * wide_columns * wide_rows.saturating_sub(1);
    let terminal_edges = 2 * wide_rows.min(u64::from(cells));
    let edges = horizontal_edges + vertical_edges + terminal_edges;
    check_edge_count(edges, EDGE_LIMIT)?;

    let mut ends = Vec::with_capacity(edges as usize);
    for node in 0..cells {
        let (row, column) = (node / columns, node % columns);
        if column + 1 < columns {
            ends.push(edge(node, node + 1));
        }
        if row + 1 < rows {
            ends.push(edge(node, node + columns));
            ends.push(edge(node + columns, node));
        }
    }
    let (source, sink) = (cells, cells + 1);
    ends.extend(
        (0..cells)
            .filter(|node| node % columns == 0)
            .map(|node| edge(source, node)),
    );
    ends.extend(
        (0..cells)
            .filter(|node| node % columns == columns - 1)
            .map(|node| edge(node, sink)),
    );
    Ok(Digraph::from_ends(nodes, ends))
}

/// Generates cliques joined in a ring by a few random edges, the shape whose minimum
/// cut splits the ring between cliques when the bridges are light, rather than cutting
/// off a single node.
///
/// Clique `c` holds the `clique_size` nodes from `c * clique_size` up, and its edges come
/// first, sorted by lower end, then higher. The bridges are the last edges of the graph:
/// `bridges` distinct edges from each clique to the next, drawn uniformly, with their
/// end in the first of the two cliques first. The last clique joins the first to close
/// the ring, unless there are only two cliques, which share one set of bridges so that
/// the graph stays simple.
///
/// Returns [`GeneratorError::TooManyNodes`] if the nodes exceed a `u32`, and
/// [`GeneratorError::TooManyEdges`] if `bridges` exceeds `clique_size * clique_size`.
pub fn ring_of_cliques(cliques: u32, clique_size: u32, bridges: u32, seed: u64) -> Result<Graph, GeneratorError> {
    let requested = u64::from(cliques) * u64::from(clique_size);
    let nodes = u32::try_from(requested).map_err(|_| GeneratorError::TooManyNodes { requested })?;
    let links = match cliques {
        0 | 1 => 0,
        2 => 1,
        _ => cliques,
    };
    let edges = u64::from(cliques) * unordered_pair_count(clique_size) + u64::from(links) * u64::from(bridges);
    check_edge_count(edges, EDGE_LIMIT)?;

    let mut ends = Vec::with_capacity(edges as usize);
    for first_node in (0..cliques).map(|clique| clique * clique_size) {
        for lower in first_node..first_node + clique_size {
            ends.extend((lower + 1..first_node + clique_size).map(|higher| edge(lower, higher)));
        }
    }
    let size = u64::from(clique_size);
    for link in 0..links {
        let next = (link + 1) % cliques;
        // A link's seed differs from its neighbours', so each draws its own bridges.
        for index in distinct_indices(size * size, bridges, seed.wrapping_add(u64::from(link)))? {
            let (offset, next_offset) = ((index / size) as u32, (index % size) as u32);
            ends.push(edge(link * clique_size + offset, next * clique_size + next_offset));
        }
    }
    Ok(Graph::from_ends(nodes, ends))
}

/// Returns the Petersen graph, 10 nodes of degree 3 and girth 5.
///
/// Nodes 0 to 4 form the outer cycle, and node `i + 5` joins node `i` and the inner
/// nodes two steps from it. For each `i`, the outer edge comes first, then the spoke,
/// then the inner edge.
pub fn petersen() -> Graph {
    generalised_petersen(5, 2)
}

/// Returns the Heawood graph, 14 nodes of degree 3 and girth 6, the incidence graph of
/// the Fano plane.
///
/// It is the cycle through the nodes in id order, with a chord from each even node to
/// the node five further on. For each node, its cycle edge comes first, then its chord.
pub fn heawood() -> Graph {
    let mut ends = Vec::with_capacity(21);
    for node in 0..14 {
        ends.push(edge(node, (node + 1) % 14));
        if node % 2 == 0 {
            ends.push(edge(node, (node + 5) % 14));
        }
    }
    Graph::from_ends(14, ends)
}

/// Returns the graph of the tetrahedron, 4 nodes of degree 3, with its edges in the
/// order of [`complete`].
pub fn tetrahedron() -> Graph {
    Graph::from_ends(4, clique_ends(4))
}

/// Returns the graph of the cube, 8 nodes of degree 3.
///
/// Nodes 0 to 3 form one face, and node `i + 4` is opposite node `i` on the other face.
/// For each `i`, the edge of the first face comes first, then the edge between the
/// faces, then the edge of the second face.
pub fn cube() -> Graph {
    generalised_petersen(4, 1)
}

/// Returns the graph of the octahedron, 6 nodes of degree 4.
///
/// Nodes `i` and `i + 3` are opposite corners, and every other pair of nodes is an edge,
/// in the order of [`complete`].
pub fn octahedron() -> Graph {
    let mut ends = clique_ends(6);
    ends.retain(|[first, second]| first.index() + 3 != second.index());
    Graph::from_ends(6, ends)
}

/// Returns the graph of the dodecahedron, 20 nodes of degree 3.
///
/// Nodes 0 to 9 form a cycle, and node `i + 10` joins node `i` and the nodes from 10 up
/// that are two steps from it. For each `i`, the edge of the cycle comes first, then the
/// edge from `i` to `i + 10`, then the edge from `i + 10`.
pub fn dodecahedron() -> Graph {
    generalised_petersen(10, 2)
}

/// Returns the graph of the icosahedron, 12 nodes of degree 5.
///
/// Node 0 joins the ring of nodes 1 to 5, node 11 the ring of nodes 6 to 10, and each
/// node `i` of the first ring joins two neighbours on the second, node `i + 5` and the
/// one after it. For each `i`, the edges are those from node 0 to `i`, along the first
/// ring, the two between the rings, along the second ring and from `i + 5` to node 11.
pub fn icosahedron() -> Graph {
    let ends = (0..5)
        .flat_map(|position| {
            let next = (position + 1) % 5;
            let (upper, next_upper) = (1 + position, 1 + next);
            let (lower, next_lower) = (6 + position, 6 + next);
            [
                edge(0, upper),
                edge(upper, next_upper),
                edge(upper, lower),
                edge(upper, next_lower),
                edge(lower, next_lower),
                edge(lower, 11),
            ]
        })
        .collect();
    Graph::from_ends(12, ends)
}

/// Returns a cycle of `rungs` nodes, each joined by a rung to its own inner node, with
/// inner nodes `step` apart joined to each other. It is simple when `rungs` is at least 3
/// and `step` lies strictly between zero and half of `rungs`.
fn generalised_petersen(rungs: u32, step: u32) -> Graph {
    let ends = (0..rungs)
        .flat_map(|outer| {
            let inner = rungs + outer;
            [
                edge(outer, (outer + 1) % rungs),
                edge(outer, inner),
                edge(inner, rungs + (outer + step) % rungs),
            ]
        })
        .collect();
    Graph::from_ends(2 * rungs, ends)
}

/// Generates a random recursive tree: each node after the first joins an
/// earlier node chosen uniformly. Edge `e` is `[parent, e + 1]`.
///
/// This is not uniform over labelled trees. Depth grows with the logarithm of
/// `nodes`, and [`path`] covers deep trees.
pub fn random_tree(nodes: u32, seed: u64) -> Result<Graph, GeneratorError> {
    check_edge_count(u64::from(nodes.saturating_sub(1)), EDGE_LIMIT)?;
    let mut random = SplitMix64::new(seed);
    let ends = (1..nodes)
        .map(|node| edge(random.below(u64::from(node)) as u32, node))
        .collect();
    Ok(Graph::from_ends(nodes, ends))
}

/// Generates a Barabási-Albert graph, which grows by preferential attachment: each node
/// from node `attachments` on joins `attachments` distinct earlier nodes.
///
/// The first of them joins every earlier node, which makes a star. Each later node draws
/// its neighbours one at a time, an earlier node with probability proportional to its
/// degree before this node arrived, and draws again when it repeats one. The graph has
/// `(nodes - attachments) * attachments` edges and is connected unless `attachments` is
/// zero. Each edge has its lower end first, and edges are sorted by higher end, then
/// lower.
///
/// Returns [`GeneratorError::TooFewNodes`] if `nodes` is at most `attachments`.
pub fn barabasi_albert(nodes: u32, attachments: u32, seed: u64) -> Result<Graph, GeneratorError> {
    check_node_count(nodes, u64::from(attachments) + 1)?;
    let edges = u64::from(nodes - attachments) * u64::from(attachments);
    check_edge_count(edges, EDGE_LIMIT)?;
    let mut random = SplitMix64::new(seed);
    let mut ends = Vec::with_capacity(edges as usize);
    ends.extend((0..attachments).map(|neighbour| edge(neighbour, attachments)));
    for node in attachments + 1..nodes {
        let mut neighbours = BTreeSet::new();
        while neighbours.len() < attachments as usize {
            // A node is an end of as many edges as its degree, so a uniform end is a
            // node drawn in proportion to its degree.
            let end = random.below(2 * ends.len() as u64) as usize;
            neighbours.insert(ends[end / 2][end % 2]);
        }
        ends.extend(neighbours.into_iter().map(|neighbour| [neighbour, NodeId::new(node)]));
    }
    Ok(Graph::from_ends(nodes, ends))
}

/// Generates a random k-tree of treewidth `width`: a clique of the first
/// `width + 1` nodes, then each later node joined to a `width`-clique of the
/// nodes before it.
///
/// A node picks its clique by taking a uniformly chosen earlier
/// `(width + 1)`-clique, the first one or one that a node formed with its
/// neighbours, and leaving out one of its nodes uniformly. The graph has
/// `width * (width + 1) / 2 + (nodes - width - 1) * width` edges: those of the
/// first clique, in the order of [`complete`], then those of each later node in
/// id order, each to its earlier neighbours in id order.
///
/// Returns [`GeneratorError::TooFewNodes`] if `nodes` is at most `width`.
pub fn k_tree(nodes: u32, width: u32, seed: u64) -> Result<Graph, GeneratorError> {
    check_node_count(nodes, u64::from(width) + 1)?;
    check_edge_count(bounded_width_edge_count(nodes, width), EDGE_LIMIT)?;
    let clique_size = width as usize + 1;
    let mut random = SplitMix64::new(seed);
    let mut ends = clique_ends(width + 1);
    // The (width + 1)-cliques, one after another, each in id order: the first
    // clique, then each later node after its earlier neighbours.
    let mut cliques: Vec<u32> = (0..=width).collect();
    for node in width + 1..nodes {
        let start = random.below((cliques.len() / clique_size) as u64) as usize * clique_size;
        let left_out = start + random.below(clique_size as u64) as usize;
        let neighbours: Vec<u32> = (start..start + clique_size)
            .filter(|&position| position != left_out)
            .map(|position| cliques[position])
            .collect();
        ends.extend(neighbours.iter().map(|&neighbour| edge(neighbour, node)));
        cliques.extend(neighbours);
        cliques.push(node);
    }
    Ok(Graph::from_ends(nodes, ends))
}

/// Generates a partial k-tree: `edges` edges drawn uniformly from those of the
/// [`k_tree`] with the same `nodes`, `width` and `seed`, in their order there.
/// Its treewidth is at most `width`.
///
/// Returns the errors of [`k_tree`], and [`GeneratorError::TooManyEdges`] if
/// `edges` exceeds the k-tree's edges.
pub fn partial_k_tree(nodes: u32, width: u32, edges: u32, seed: u64) -> Result<Graph, GeneratorError> {
    let tree = k_tree(nodes, width, seed)?;
    let kept = distinct_indices(u64::from(tree.edge_count()), edges, seed.wrapping_add(1))?;
    let ends = kept.into_iter().map(|index| tree.edges()[index as usize]).collect();
    Ok(Graph::from_ends(nodes, ends))
}

/// Generates a random chordal graph of treewidth at most `width`, connected
/// unless `width` is zero. Reversed id order is a perfect elimination order.
///
/// Each node after the first takes a uniformly chosen earlier node and that
/// node's earlier neighbours, which form a clique. It joins a uniformly chosen
/// subset of them, of a size drawn uniformly from 1 to `width` or to all of them
/// if there are fewer. With `width` zero, no node joins any other. Each edge has its lower end first, and edges are sorted
/// by higher end, then lower.
///
/// Returns [`GeneratorError::TooManyEdges`] if a [`k_tree`] of this size could
/// exceed the edge limit.
pub fn random_chordal(nodes: u32, width: u32, seed: u64) -> Result<Graph, GeneratorError> {
    check_edge_count(bounded_width_edge_count(nodes, width), EDGE_LIMIT)?;
    let mut random = SplitMix64::new(seed);
    let mut earlier_neighbours: Vec<Vec<u32>> = Vec::with_capacity(nodes as usize);
    let mut ends = Vec::new();
    for node in 0..nodes {
        let mut neighbours = Vec::new();
        if node > 0 {
            let anchor = random.below(u64::from(node)) as u32;
            neighbours.extend_from_slice(&earlier_neighbours[anchor as usize]);
            neighbours.push(anchor);
            let most = neighbours.len().min(width as usize);
            let count = if most == 0 {
                0
            } else {
                1 + random.below(most as u64) as usize
            };
            keep_random_subset(&mut neighbours, count, &mut random);
        }
        ends.extend(neighbours.iter().map(|&neighbour| edge(neighbour, node)));
        earlier_neighbours.push(neighbours);
    }
    Ok(Graph::from_ends(nodes, ends))
}

/// Generates a random series-parallel graph with terminals 0 and 1, so of
/// treewidth at most 2.
///
/// It starts from the edge between the terminals. Each later node takes a
/// uniformly chosen edge and, with even odds, either subdivides it, a series
/// step, or joins both its ends, a parallel step that keeps the graph simple.
/// Subdividing edge `[first, second]` makes it `[first, node]` and appends
/// `[node, second]`, and joining its ends appends `[first, node]`, then
/// `[node, second]`.
///
/// Returns [`GeneratorError::TooFewNodes`] if `nodes` is below 2.
pub fn series_parallel(nodes: u32, seed: u64) -> Result<Graph, GeneratorError> {
    check_node_count(nodes, 2)?;
    check_edge_count(2 * u64::from(nodes) - 3, EDGE_LIMIT)?;
    let mut random = SplitMix64::new(seed);
    let mut ends = vec![edge(0, 1)];
    for node in 2..nodes {
        let index = random.below(ends.len() as u64) as usize;
        let [first, second] = ends[index];
        let is_series = random.below(2) == 0;
        if is_series {
            ends[index] = [first, NodeId::new(node)];
        } else {
            ends.push([first, NodeId::new(node)]);
        }
        ends.push([NodeId::new(node), second]);
    }
    Ok(Graph::from_ends(nodes, ends))
}

/// Generates a random planar triangulation, an Apollonian network: a planar graph to
/// which no edge can be added without losing planarity or making it a multigraph. It has
/// `3 * nodes - 6` edges, and any drawing of it has `2 * nodes - 4` faces, all triangles.
///
/// It starts from the triangle of nodes 0, 1 and 2, which has an inner and an outer
/// face. Each later node is placed in a uniformly chosen face and joined to that face's
/// three corners, which splits the face in three. The edges are those of the first
/// triangle, in the order of [`complete`], then those of each later node in id order,
/// each to its three corners in id order.
///
/// Returns [`GeneratorError::TooFewNodes`] if `nodes` is below 3.
pub fn planar_triangulation(nodes: u32, seed: u64) -> Result<Graph, GeneratorError> {
    check_node_count(nodes, 3)?;
    check_edge_count(3 * u64::from(nodes) - 6, EDGE_LIMIT)?;
    let mut random = SplitMix64::new(seed);
    let mut ends = clique_ends(3);
    let mut faces = vec![[0, 1, 2]; 2];
    for node in 3..nodes {
        let index = random.below(faces.len() as u64) as usize;
        let [first, second, third] = faces[index];
        ends.extend([first, second, third].map(|corner| edge(corner, node)));
        faces[index] = [first, second, node];
        faces.extend([[first, third, node], [second, third, node]]);
    }
    Ok(Graph::from_ends(nodes, ends))
}

/// Generates a simple undirected graph drawn uniformly from those with `nodes`
/// nodes and exactly `edges` edges, the G(n, m) model.
///
/// Each edge has its lower end first, and edges are sorted by higher end, then
/// lower. Returns [`GeneratorError::TooManyEdges`] if `edges` exceeds the number
/// of pairs of nodes. A dense request costs no more per edge than a sparse one.
pub fn gnm(nodes: u32, edges: u32, seed: u64) -> Result<Graph, GeneratorError> {
    Ok(Graph::from_ends(nodes, random_ascending_pairs(nodes, edges, seed)?))
}

/// Generates a random simple graph in which every node has degree `degree`.
///
/// It takes a fixed regular graph and proposes 20 random switches per edge. A switch
/// replaces two edges `u-v` and `x-y` by `u-y` and `x-v`, and is made only if the graph
/// stays simple. If `degree` is above half of `nodes - 1`, it does this to the graph of
/// the missing edges, where more proposals succeed. The work is fixed by `nodes` and
/// `degree`, so every valid request ends, up to the complete graph.
///
/// The distribution is not exactly uniform over the simple regular graphs. Uniform is the
/// limit as the number of proposals grows, and nothing is proved here about how close this
/// fixed number comes to it.
///
/// Each edge has its lower end first, and edges are sorted by lower end, then higher.
/// With `s` the smaller of `degree` and `nodes - 1 - degree`, the time is
/// O(`nodes * s * s`), and O(`nodes * nodes * log s`) more for a graph made from its
/// missing edges.
///
/// Returns [`GeneratorError::NotGraphical`] if `degree` is not below a nonzero `nodes`,
/// or if both are odd.
pub fn random_regular(nodes: u32, degree: u32, seed: u64) -> Result<Graph, GeneratorError> {
    if nodes == 0 {
        return Ok(Graph::from_ends(0, Vec::new()));
    }
    if degree >= nodes || (nodes % 2 == 1 && degree % 2 == 1) {
        return Err(GeneratorError::NotGraphical);
    }
    let edges = u64::from(nodes) * u64::from(degree) / 2;
    check_edge_count(edges, EDGE_LIMIT)?;

    let missing_degree = nodes - 1 - degree;
    let is_complement = missing_degree < degree;
    let mut adjacency = RegularAdjacency::circulant(nodes, degree.min(missing_degree));
    adjacency.propose_switches(&mut SplitMix64::new(seed));

    let mut ends = Vec::with_capacity(edges as usize);
    for lower in 0..nodes {
        let neighbours = adjacency.neighbours_mut(lower);
        neighbours.sort_unstable();
        if is_complement {
            let is_missing = |higher: &u32| neighbours.binary_search(higher).is_ok();
            ends.extend(
                (lower + 1..nodes)
                    .filter(|higher| !is_missing(higher))
                    .map(|higher| edge(lower, higher)),
            );
        } else {
            let first_higher = neighbours.partition_point(|&neighbour| neighbour < lower);
            ends.extend(neighbours[first_higher..].iter().map(|&higher| edge(lower, higher)));
        }
    }
    Ok(Graph::from_ends(nodes, ends))
}

/// The switches that [`random_regular`] proposes per edge.
const SWITCHES_PER_EDGE: u64 = 20;

/// A simple regular graph under random switches. Every edge has a slot at each of its ends.
struct RegularAdjacency {
    degree: usize,
    /// The neighbours of each node in turn, `degree` slots per node.
    neighbours: Vec<u32>,
}

impl RegularAdjacency {
    /// Joins each node to the nodes at distance up to `degree / 2` around a ring, and to
    /// the opposite node if `degree` is odd. This needs `degree` below `nodes`, and
    /// `nodes` even if `degree` is odd.
    fn circulant(nodes: u32, degree: u32) -> Self {
        let reach = degree / 2;
        let opposite = (degree % 2 == 1).then_some(nodes / 2);
        let offsets: Vec<u32> = (1..=reach).chain(opposite).chain(nodes - reach..nodes).collect();
        let neighbours = (0..nodes)
            .flat_map(|node| {
                offsets
                    .iter()
                    .map(move |&offset| ((u64::from(node) + u64::from(offset)) % u64::from(nodes)) as u32)
            })
            .collect();
        Self {
            degree: degree as usize,
            neighbours,
        }
    }

    /// Proposes [`SWITCHES_PER_EDGE`] switches per edge, each of two slots drawn uniformly.
    ///
    /// A switch and its reverse are equally likely, and switches connect all simple graphs
    /// of the same degrees, so the limit distribution is uniform.
    fn propose_switches(&mut self, random: &mut SplitMix64) {
        let slots = self.neighbours.len() as u64;
        for _ in 0..slots / 2 * SWITCHES_PER_EDGE {
            let first_slot = random.below(slots) as usize;
            let second_slot = random.below(slots) as usize;
            self.switch_if_simple(first_slot, second_slot);
        }
    }

    /// Swaps the neighbours in two slots, unless that gives a self-loop or a parallel edge.
    fn switch_if_simple(&mut self, first_slot: usize, second_slot: usize) {
        let (first, second) = ((first_slot / self.degree) as u32, (second_slot / self.degree) as u32);
        let (first_neighbour, second_neighbour) = (self.neighbours[first_slot], self.neighbours[second_slot]);
        let can_join = |node: u32, other: u32| node != other && !self.neighbours(node).contains(&other);
        if !can_join(first, second_neighbour) || !can_join(second, first_neighbour) {
            return;
        }
        self.neighbours[first_slot] = second_neighbour;
        self.neighbours[second_slot] = first_neighbour;
        self.replace_neighbour(first_neighbour, first, second);
        self.replace_neighbour(second_neighbour, second, first);
    }

    fn replace_neighbour(&mut self, node: u32, old: u32, new: u32) {
        let slot = self
            .neighbours_mut(node)
            .iter_mut()
            .find(|neighbour| **neighbour == old)
            .expect("every edge has a slot at both of its ends");
        *slot = new;
    }

    fn neighbours(&self, node: u32) -> &[u32] {
        let start = node as usize * self.degree;
        &self.neighbours[start..start + self.degree]
    }

    fn neighbours_mut(&mut self, node: u32) -> &mut [u32] {
        let start = node as usize * self.degree;
        &mut self.neighbours[start..start + self.degree]
    }
}

/// Generates a simple graph in which node `i` has degree `degrees[i]`, by the
/// Havel-Hakimi construction.
///
/// It repeatedly takes the node that needs the most edges and joins it to the nodes that
/// need the most after it, preferring lower ids on ties. Each edge has the node taken
/// first, and edges come in the order they are made. The graph is fixed by `degrees` and
/// is not a random one of those degrees.
///
/// Returns [`GeneratorError::NotGraphical`] if no simple graph has these degrees,
/// [`GeneratorError::TooManyNodes`] if there are more degrees than a `u32` can count, and
/// [`GeneratorError::TooManyEdges`] if they add up to more than twice the edge limit.
pub fn havel_hakimi(degrees: &[u32]) -> Result<Graph, GeneratorError> {
    let requested = degrees.len() as u64;
    let nodes = u32::try_from(requested).map_err(|_| GeneratorError::TooManyNodes { requested })?;
    let edges = degrees.iter().map(|&degree| u64::from(degree)).sum::<u64>() / 2;
    check_edge_count(edges, EDGE_LIMIT)?;

    let mut ends = Vec::new();
    // The nodes that still need edges, each with how many, so the neediest is on top.
    let mut unfinished: BinaryHeap<(u32, Reverse<u32>)> = (0..nodes)
        .map(|node| (degrees[node as usize], Reverse(node)))
        .filter(|&(needed, _)| needed > 0)
        .collect();
    while let Some((needed, Reverse(node))) = unfinished.pop() {
        if unfinished.len() < needed as usize {
            return Err(GeneratorError::NotGraphical);
        }
        let neighbours: Vec<_> = (0..needed).filter_map(|_| unfinished.pop()).collect();
        for (neighbour_needed, Reverse(neighbour)) in neighbours {
            ends.push(edge(node, neighbour));
            if neighbour_needed > 1 {
                unfinished.push((neighbour_needed - 1, Reverse(neighbour)));
            }
        }
    }
    Ok(Graph::from_ends(nodes, ends))
}

/// Generates a simple directed graph drawn uniformly from those with `nodes`
/// nodes and exactly `edges` edges.
///
/// Opposite edges between two nodes are distinct and may both appear, and there
/// are no self-loops. Edges are sorted by source, then target. Returns
/// [`GeneratorError::TooManyEdges`] if `edges` exceeds the number of ordered
/// pairs of different nodes.
pub fn directed_gnm(nodes: u32, edges: u32, seed: u64) -> Result<Digraph, GeneratorError> {
    let targets_per_source = u64::from(nodes.saturating_sub(1));
    let indices = distinct_indices(u64::from(nodes) * targets_per_source, edges, seed)?;
    let ends = indices
        .into_iter()
        .map(|index| {
            let source = (index / targets_per_source) as u32;
            let target = (index % targets_per_source) as u32;
            // Targets skip the source, which is what rules out self-loops.
            edge(source, target + u32::from(target >= source))
        })
        .collect();
    Ok(Digraph::from_ends(nodes, ends))
}

/// Generates a directed graph in which node 0 reaches every node: the edges of a
/// [`random_tree`], each from parent to child, then `extra_edges` edges of a
/// [`directed_gnm`] graph.
///
/// The tree comes first, so edge `e` for `e` below `nodes - 1` enters node `e + 1`. An
/// extra edge can run parallel to a tree edge, and there are no self-loops. Returns
/// [`GeneratorError::TooManyEdges`] if `extra_edges` exceeds the number of ordered pairs
/// of different nodes, or the total exceeds the edge limit.
pub fn rooted_gnm(nodes: u32, extra_edges: u32, seed: u64) -> Result<Digraph, GeneratorError> {
    check_edge_count(u64::from(nodes.saturating_sub(1)) + u64::from(extra_edges), EDGE_LIMIT)?;
    let tree = random_tree(nodes, seed)?;
    let extra = directed_gnm(nodes, extra_edges, seed.wrapping_add(1))?;
    let ends = tree.edges().iter().chain(extra.edges()).copied().collect();
    Ok(Digraph::from_ends(nodes, ends))
}

/// Generates the edges of a random walk of `edges` steps from node 0, each to a node
/// drawn uniformly, so that the edges in id order form an Euler trail.
///
/// Edge `e` runs from the walk's node before step `e` to its node after it. A step can
/// stay put, which gives a self-loop, and can repeat an earlier step, which gives a
/// parallel edge. If `closed`, the last step returns to node 0, so the trail is an Euler
/// circuit. Nodes the walk never visits have no edges. Returns
/// [`GeneratorError::TooFewNodes`] for steps without nodes and
/// [`GeneratorError::TooManyEdges`] beyond the edge limit.
pub fn random_walk(nodes: u32, edges: u32, closed: bool, seed: u64) -> Result<Graph, GeneratorError> {
    Ok(Graph::from_ends(nodes, random_walk_ends(nodes, edges, closed, seed)?))
}

/// Generates the [`random_walk`] with the same parameters as a digraph, each edge
/// directed along the walk's step.
pub fn directed_random_walk(nodes: u32, edges: u32, closed: bool, seed: u64) -> Result<Digraph, GeneratorError> {
    Ok(Digraph::from_ends(nodes, random_walk_ends(nodes, edges, closed, seed)?))
}

fn random_walk_ends(nodes: u32, edges: u32, closed: bool, seed: u64) -> Result<Vec<[NodeId; 2]>, GeneratorError> {
    check_edge_count(u64::from(edges), EDGE_LIMIT)?;
    if edges > 0 {
        check_node_count(nodes, 1)?;
    }
    let mut random = SplitMix64::new(seed);
    let mut node = 0;
    let steps = (0..edges).map(|step| {
        let next = if closed && step + 1 == edges {
            0
        } else {
            random.below(u64::from(nodes)) as u32
        };
        edge(std::mem::replace(&mut node, next), next)
    });
    Ok(steps.collect())
}

/// A bipartite graph with its sides, from [`random_bipartite`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RandomBipartite {
    /// The graph. Nodes below the size of the left side are on the left.
    pub graph: Graph,
    /// The two sides of `graph`.
    pub sides: Sides,
}

/// Generates a simple bipartite graph drawn uniformly from those with `left`
/// nodes on the left, `right` on the right and exactly `edges` edges.
///
/// The left side holds the lowest node ids. Each edge has its left end first,
/// and edges are sorted by left end, then right. Returns
/// [`GeneratorError::TooManyNodes`] if the sides together exceed a `u32`, and
/// [`GeneratorError::TooManyEdges`] if `edges` exceeds `left * right`.
pub fn random_bipartite(left: u32, right: u32, edges: u32, seed: u64) -> Result<RandomBipartite, GeneratorError> {
    let requested = u64::from(left) + u64::from(right);
    let nodes = u32::try_from(requested).map_err(|_| GeneratorError::TooManyNodes { requested })?;
    let indices = distinct_indices(u64::from(left) * u64::from(right), edges, seed)?;
    let ends = indices
        .into_iter()
        .map(|index| {
            let (left_node, right_offset) = (index / u64::from(right), index % u64::from(right));
            edge(left_node as u32, left + right_offset as u32)
        })
        .collect();
    let graph = Graph::from_ends(nodes, ends);
    let is_right = (0..nodes).map(|node| node >= left).collect();
    let sides = Sides::new(&graph, is_right).expect("every generated edge joins the left side to the right");
    Ok(RandomBipartite { graph, sides })
}

/// Generates a directed acyclic graph drawn uniformly from those with `nodes`
/// nodes and exactly `edges` edges that all run from a lower id to a higher one.
///
/// Node id order is therefore a topological order. Edges are sorted by target,
/// then source. Returns [`GeneratorError::TooManyEdges`] if `edges` exceeds the
/// number of pairs of nodes.
pub fn random_dag(nodes: u32, edges: u32, seed: u64) -> Result<Digraph, GeneratorError> {
    Ok(Digraph::from_ends(nodes, random_ascending_pairs(nodes, edges, seed)?))
}

/// A satisfiable 2-SAT formula with an assignment that satisfies it, from
/// [`planted_two_sat`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlantedTwoSat {
    pub formula: Formula,
    /// A value per variable, which satisfies every clause of `formula`.
    pub assignment: Vec<bool>,
}

/// Generates a 2-SAT formula of `variables` variables and `clauses` clauses that a
/// random assignment satisfies.
///
/// The assignment comes first, a uniform value per variable. Each clause is then drawn
/// uniformly among the ordered pairs of literals that the assignment satisfies, so its
/// two literals may share a variable, and two equal literals are a clause of one. Returns
/// [`GeneratorError::NoVariables`] for clauses without variables and
/// [`GeneratorError::Formula`] beyond the limits of a [`Formula`].
pub fn planted_two_sat(variables: u32, clauses: u32, seed: u64) -> Result<PlantedTwoSat, GeneratorError> {
    two_sat::check_size(variables, clauses as usize).map_err(GeneratorError::Formula)?;
    if variables == 0 && clauses > 0 {
        return Err(GeneratorError::NoVariables { clauses });
    }
    let mut random = SplitMix64::new(seed);
    let assignment: Vec<bool> = (0..variables).map(|_| random.below(2) == 1).collect();
    let draw_literal = |random: &mut SplitMix64| {
        let variable = random.below(u64::from(variables)) as u32;
        if random.below(2) == 1 {
            Literal::negative(variable)
        } else {
            Literal::positive(variable)
        }
    };
    let mut drawn = Vec::with_capacity(clauses as usize);
    while drawn.len() < clauses as usize {
        let clause = [draw_literal(&mut random), draw_literal(&mut random)];
        if clause.iter().any(|literal| literal.is_true(&assignment)) {
            drawn.push(clause);
        }
    }
    let formula =
        Formula::new(variables, drawn).expect("the counts are checked and every variable is drawn below them");
    Ok(PlantedTwoSat { formula, assignment })
}

/// The largest flow that [`planted_circulation`] plants on an edge, and the most room it
/// leaves on either side of it.
const PLANTED_FLOW_LIMIT: u64 = 100;

/// A feasible circulation instance with a flow that meets its bounds and supplies, from
/// [`planted_circulation`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlantedCirculation {
    pub instance: circulation::Instance,
    /// A flow per edge, which meets every bound and every supply of `instance`.
    pub flows: Vec<i64>,
}

/// Generates a [`directed_gnm`] digraph with bounds and supplies that a random flow meets.
///
/// The flow comes first, a uniform value from 0 to 100 per edge. Each lower bound is then
/// drawn uniformly from 0 to the edge's flow, and each upper bound from the flow to 100
/// more, except that one edge in eight has no upper bound. Each node's supply is its
/// outflow minus its inflow under the flow. The graph is that of `directed_gnm` with the
/// same parameters, and its errors are the same, except that the
/// [`circulation`] solve needs two more nodes and an arc per node, so
/// [`GeneratorError::TooManyNodes`] and [`GeneratorError::TooManyEdges`] refuse a graph
/// too large for those.
pub fn planted_circulation(nodes: u32, edges: u32, seed: u64) -> Result<PlantedCirculation, GeneratorError> {
    if nodes > u32::MAX - 2 {
        let requested = u64::from(nodes) + 2;
        return Err(GeneratorError::TooManyNodes { requested });
    }
    check_edge_count(u64::from(edges) + u64::from(nodes), EDGE_LIMIT)?;
    let graph = directed_gnm(nodes, edges, seed)?;
    let mut random = SplitMix64::new(seed.wrapping_add(1));
    let mut supplies = vec![0; nodes as usize];
    let mut flows = Vec::with_capacity(edges as usize);
    let mut lower_bounds = Vec::with_capacity(edges as usize);
    let mut upper_bounds = Vec::with_capacity(edges as usize);
    for &[tail, head] in graph.edges() {
        let flow = random.below(PLANTED_FLOW_LIMIT + 1) as i64;
        let lower = flow - random.below(flow as u64 + 1) as i64;
        let is_unbounded = random.below(8) == 0;
        let room = random.below(PLANTED_FLOW_LIMIT + 1) as i64;
        supplies[tail.index()] += flow;
        supplies[head.index()] -= flow;
        flows.push(flow);
        lower_bounds.push(lower);
        upper_bounds.push(if is_unbounded { i64::MAX } else { flow + room });
    }
    let instance = circulation::Instance::new(graph, supplies, lower_bounds, upper_bounds)
        .expect("the planted flow balances the supplies, and the totals are far from the range limit");
    Ok(PlantedCirculation { instance, flows })
}

/// Fills `weights` with independent values drawn uniformly from `range`. The
/// values depend only on `seed`, `range` and their position in the slice.
///
/// Give a graph and its weights different seeds, because they would otherwise
/// share one random stream. Returns [`GeneratorError::EmptyRange`] if `range`
/// holds no values.
pub fn fill_weights(weights: &mut [i64], range: RangeInclusive<i64>, seed: u64) -> Result<(), GeneratorError> {
    let (min, max) = range.into_inner();
    if min > max {
        return Err(GeneratorError::EmptyRange { min, max });
    }
    let mut random = SplitMix64::new(seed);
    let largest_offset = max.abs_diff(min);
    for weight in weights {
        *weight = min.wrapping_add_unsigned(at_most(&mut random, largest_offset));
    }
    Ok(())
}

/// Places each node of `graph` at a point drawn uniformly from the square of
/// integer coordinates 0 to `side`, and returns, per edge, the Euclidean distance
/// between the points of its ends, rounded to the nearest integer.
///
/// These are the geometric costs of the assignment literature, which are metric and
/// so give near ties between neighbouring pairs. Points depend only on `seed`, `side`
/// and node ids.
pub fn point_distances(graph: &Graph, side: u32, seed: u64) -> Vec<i64> {
    let mut random = SplitMix64::new(seed);
    let mut coordinate = || at_most(&mut random, u64::from(side)) as i64;
    let points: Vec<[i64; 2]> = (0..graph.node_count()).map(|_| [coordinate(), coordinate()]).collect();
    let distance = |&[first, second]: &[NodeId; 2]| {
        let ([x0, y0], [x1, y1]) = (points[first.index()], points[second.index()]);
        let squared = u128::from((x0 - x1).unsigned_abs()).pow(2) + u128::from((y0 - y1).unsigned_abs()).pow(2);
        rounded_square_root(squared) as i64
    };
    graph.edges().iter().map(distance).collect()
}

/// Returns, per edge of `graph`, the cost `scale * i * j`, where i and j are the
/// positions of its ends within their sides, counted from 1 in node id order.
///
/// These are McGeoch's product costs, on which every row prefers the same columns,
/// so shortest augmenting paths displace many earlier choices. On a complete graph
/// with equal sides, the optimum pairs position i with position n + 1 − i. Returns
/// [`GeneratorError::CostOverflow`] if a cost exceeds the range of an `i64`.
pub fn product_costs(graph: &Graph, sides: &Sides, scale: i64) -> Result<Vec<i64>, GeneratorError> {
    let mut counts = [0_i64; 2];
    let positions: Vec<i64> = (0..graph.node_count())
        .map(|node| {
            let count = &mut counts[usize::from(sides.is_right(NodeId::new(node)))];
            *count += 1;
            *count
        })
        .collect();
    let product = |&[first, second]: &[NodeId; 2]| {
        scale
            .checked_mul(positions[first.index()])
            .and_then(|cost| cost.checked_mul(positions[second.index()]))
            .ok_or(GeneratorError::CostOverflow)
    };
    graph.edges().iter().map(product).collect()
}

/// Returns the integer nearest the square root of `value`. Halves cannot occur,
/// because (r + ½)² is never an integer.
fn rounded_square_root(value: u128) -> u128 {
    let root = value.isqrt();
    if value - root * root > root { root + 1 } else { root }
}

/// The reason a generator could not satisfy its parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneratorError {
    /// The graph would need `requested` nodes, more than a `u32` can count.
    TooManyNodes { requested: u64 },
    /// The family needs at least `minimum` nodes, and `requested` were asked for.
    TooFewNodes { requested: u64, minimum: u64 },
    /// The graph would need `requested` edges, and it can have at most `limit`.
    TooManyEdges { requested: u64, limit: u64 },
    /// No simple graph has the degrees asked for.
    NotGraphical,
    /// A weight range holds no values, because `min` is above `max`.
    EmptyRange { min: i64, max: i64 },
    /// A formula would need `clauses` clauses but has no variables.
    NoVariables { clauses: u32 },
    /// A formula would exceed its limits.
    Formula(FormulaError),
    /// A generated cost would exceed the range of an `i64`.
    CostOverflow,
}

impl Display for GeneratorError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyNodes { requested } => {
                write!(formatter, "{requested} nodes do not fit in 32 bits")
            }
            Self::TooFewNodes { requested, minimum } => {
                write!(formatter, "{requested} nodes are fewer than the {minimum} needed")
            }
            Self::TooManyEdges { requested, limit } => {
                write!(formatter, "{requested} edges exceed the limit of {limit}")
            }
            Self::NotGraphical => write!(formatter, "no simple graph has the degrees asked for"),
            Self::EmptyRange { min, max } => write!(formatter, "the weight range {min}..={max} is empty"),
            Self::NoVariables { clauses } => write!(formatter, "{clauses} clauses need at least one variable"),
            Self::Formula(error) => write!(formatter, "{error}"),
            Self::CostOverflow => write!(formatter, "a generated cost exceeds the range of an i64"),
        }
    }
}

impl Error for GeneratorError {}

fn edge(first: u32, second: u32) -> [NodeId; 2] {
    [NodeId::new(first), NodeId::new(second)]
}

fn check_edge_count(requested: u64, available: u64) -> Result<(), GeneratorError> {
    let limit = available.min(EDGE_LIMIT);
    if requested > limit {
        return Err(GeneratorError::TooManyEdges { requested, limit });
    }
    Ok(())
}

fn check_node_count(requested: u32, minimum: u64) -> Result<(), GeneratorError> {
    let requested = u64::from(requested);
    if requested < minimum {
        return Err(GeneratorError::TooFewNodes { requested, minimum });
    }
    Ok(())
}

fn unordered_pair_count(nodes: u32) -> u64 {
    u64::from(nodes) * u64::from(nodes.saturating_sub(1)) / 2
}

/// Returns the most edges a graph on `nodes` nodes of treewidth at most `width`
/// can have, which a k-tree reaches. The total stays below `nodes * width`, so
/// it fits in a `u64`.
fn bounded_width_edge_count(nodes: u32, width: u32) -> u64 {
    if nodes <= width {
        return unordered_pair_count(nodes);
    }
    let (wide_nodes, wide_width) = (u64::from(nodes), u64::from(width));
    unordered_pair_count(width + 1) + (wide_nodes - wide_width - 1) * wide_width
}

/// Returns the edges of a clique on the first `nodes` nodes, in order of their
/// first and then their second end.
fn clique_ends(nodes: u32) -> Vec<[NodeId; 2]> {
    (0..nodes)
        .flat_map(|first| (first + 1..nodes).map(move |second| edge(first, second)))
        .collect()
}

/// Keeps a uniformly chosen subset of `count` of `items`, sorted, by a partial
/// Fisher-Yates shuffle.
fn keep_random_subset(items: &mut Vec<u32>, count: usize, random: &mut SplitMix64) {
    for position in 0..count {
        let pick = position + random.below((items.len() - position) as u64) as usize;
        items.swap(position, pick);
    }
    items.truncate(count);
    items.sort_unstable();
}

/// Draws `edges` distinct pairs of nodes, each with its lower node first, sorted
/// by higher node, then lower.
fn random_ascending_pairs(nodes: u32, edges: u32, seed: u64) -> Result<Vec<[NodeId; 2]>, GeneratorError> {
    let indices = distinct_indices(unordered_pair_count(nodes), edges, seed)?;
    // Pair indices count up through (0, 1), (0, 2), (1, 2), (0, 3), and so on.
    // They arrive sorted, so one walk over the higher nodes decodes them with
    // integers alone.
    let mut higher = 1;
    let mut first_index_of_higher = 0;
    let mut pairs = Vec::with_capacity(indices.len());
    for index in indices {
        while index - first_index_of_higher >= u64::from(higher) {
            first_index_of_higher += u64::from(higher);
            higher += 1;
        }
        pairs.push(edge((index - first_index_of_higher) as u32, higher));
    }
    Ok(pairs)
}

/// Draws `count` distinct values below `universe`, uniformly over all such sets,
/// by Floyd's algorithm. A duplicate draw takes the current top value, which no
/// earlier step could reach, so there is one draw per value at any density.
fn distinct_indices(universe: u64, count: u32, seed: u64) -> Result<BTreeSet<u64>, GeneratorError> {
    let count = u64::from(count);
    check_edge_count(count, universe)?;
    let mut random = SplitMix64::new(seed);
    let mut indices = BTreeSet::new();
    for top in universe - count..universe {
        let index = random.below(top + 1);
        if !indices.insert(index) {
            indices.insert(top);
        }
    }
    Ok(indices)
}

/// Returns a value from zero to `max`, without bias.
fn at_most(random: &mut SplitMix64, max: u64) -> u64 {
    match max.checked_add(1) {
        Some(bound) => random.below(bound),
        None => random.next_u64(),
    }
}
