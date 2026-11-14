# Diameter

Maturity: experimental, on its way to preview. The module is `campion_network::diameter`,
which is its final path, and its id in run records and `algorithms.toml` is
`network.diameter`. A later task records its benchmark results and promotes it. The crate
is not published yet, and the facade reaches it as `campion::network::diameter` with the
`network` feature, which is off by default. It has no Python or C++ interface yet.

## What it does

The diameter of a graph is the largest distance between two nodes, where a distance is
the number of edges on a shortest path.

- `diameter::solve` takes a `SimpleGraph` and returns a `Diameter`: `length`, the
  diameter, `witness`, two nodes that far apart, and `certificate`, a `BoundLog` that says
  why no two nodes are farther apart.
- `diameter::DiameterWorkspace` solves like `solve`, and keeps its buffers between solves,
  so a warm workspace repeats a solve on a graph with no more nodes without allocating.
- `diameter::check` confirms a `Diameter` without trusting the solve.

An empty graph gives `DiameterError::Empty`, and a disconnected graph
`DiameterError::Disconnected`, because some distance is infinite. A single node has
diameter 0, with itself twice as the witness.

## Graph semantics

Every `Graph` is accepted, with self-loops and parallel edges. The solve runs on the simple
graph underneath it, which `SimpleGraph::new` builds, as NetworkX does: a self-loop is
ignored, and parallel edges count once. Distances are `u64` in the library, and each is
below n, which is below 2^32. The run record's cost is an `i64`, and the diameter is
narrowed by a checked conversion, so a value that did not fit a finite `i64` would be an
error rather than a wrapped value.

## The algorithm

Each search is a breadth-first search by `campion_graph::BfsWorkspace`, the reusable
search of the `traversal` module, which takes each node's neighbours in ascending order.

The diameter comes from iFUB, the iterative fringe upper bound of Crescenzi, Grossi,
Habib, Lanzi and Marino (On computing the diameter of real-world undirected graphs,
Theoretical Computer Science 514, 2013), from a 4-Sweep start:

1. 4-Sweep searches from r1, the node with the most distinct neighbours, and of those the
   lowest id. From a1, the node farthest from r1, it searches to b1, the node farthest from
   a1, and takes r2, the middle of that path. From a2, the node farthest from r2, it
   searches to b2, and the centre u is the middle of the path from a2 to b2. The middle is
   the node on the path whose distance from its start is the largest not above half the
   path's length. Every eccentricity found raises the lower bound.
2. iFUB searches from u and scans its levels, the distinct distances from u, from the
   largest down. While the lower bound is below twice the level, it searches from every
   node of the level in ascending id order and logs each eccentricity. When the lower bound
   reaches twice the level, that level is the threshold, and the lower bound is the
   diameter: two nodes within the threshold of u are at most twice it apart, and every node
   beyond it has a logged eccentricity.

A tie between farthest nodes goes to the lowest id, and the witness changes only on a
strictly larger eccentricity, so the result is a function of the input. The worst case is a
search from every node, O(nm) time, but iFUB usually needs far fewer.

## The checker

The certificate is a `BoundLog` with the centre, the threshold and each logged node with its
eccentricity, in the order iFUB searched them. `diameter::check` shares only the searches
with the solve, and requires, in order:

1. every node the result names to be a node of the graph;
2. the witness pair exactly `length` apart, by one search from its first node;
3. a centre that reaches every node, a threshold of at most half the length, and a log
   entry for every node beyond the threshold;
4. by one search from each logged node, exactly its logged eccentricity, at most the
   length.

Each failure is a named `DiameterViolation`.

## The oracle

`campion_network::brute_force::DistanceMatrix::of` finds every distance of a `Graph` by the
Floyd-Warshall algorithm, written from the definitions: it walks the input's edges rather
than the simple graph, ignores self-loops and gives each edge length 1.
`DistanceMatrix::diameter` derives the diameter, with the same typed errors. It takes O(n³)
time and O(n²) space, so it serves small graphs only. Its registry entry is
`network.brute_force`, experimental.

## Command line

```sh
cargo run --release -p campion-cli -- network diameter crates/campion-network/tests/fixtures/cycle-with-pendant.txt
```

```text
status: Optimal
cost: 4
assignment: 1 6
```

`campion network diameter` reads a DIMACS `p edge` file, a whitespace edge list, a Matrix
Market coordinate file or a METIS graph, which may be compressed as `.gz`, `.xz` or `.zst`.
A `p` line or a `%%MatrixMarket` banner decides the layout, whatever the extension.
Otherwise the extension does: `.txt`, `.edges`, `.el` and `.tsv` are edge lists, `.graph`
and `.metis` are METIS and `.mtx` is Matrix Market, and any other extension is an error.
`campion_graph::formats` documents the layouts. An edge list's nodes are its ids in
ascending order. The command ignores any weights.

The `cost` line is the diameter, and the `assignment` line the witness pair, two nodes
counted from zero. Here a six-cycle with a pendant node 6 on node 4 has diameter 4, from
node 1 to node 6.

`--json` prints the run record instead of the summary, and `--help` lists the exit codes.
An instance that cannot be read, an empty graph and a disconnected graph print an error and
exit with code 1. The outcome is always optimal, and `statistics.nodes` is zero, because it
does not count search nodes.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`network` feature.

```rust
use campion_graph::{Graph, NodeId, SimpleGraph};
use campion_network::diameter::{self, DiameterWorkspace, check};

// A six-cycle with a pendant node 6 on node 4, a parallel edge and a self-loop.
let graph = Graph::from_edges(7, &[0, 1, 2, 3, 4, 5, 4, 0, 2], &[1, 2, 3, 4, 5, 0, 6, 1, 2])?;
let simple = SimpleGraph::new(&graph);

let found = diameter::solve(&simple)?;
assert_eq!(found.length, 4);
assert_eq!(found.witness, [NodeId::new(1), NodeId::new(6)]);
assert_eq!(check(&simple, &found), Ok(()));

// A workspace keeps its buffers, so a repeated solve allocates nothing.
let mut workspace = DiameterWorkspace::new();
assert_eq!(workspace.solve(&simple)?.length, 4);
```

## Benchmarks

`benchmarks/network-diameter.toml` holds a dense random graph of 16 nodes, a ring of 800
cliques of five nodes and a series-parallel graph of 20,000 nodes, all connected. The first
entry's diameter comes from the oracle, and the other two are the solver's own results,
which the manifest test confirms with `diameter::check`. The task that promotes the network
measures records the figures here. To run it:

```sh
just bench benchmarks/network-diameter.toml > target/network-diameter.jsonl
```

`just crosscheck` compares each diameter with NetworkX's `diameter`, with `usebounds`, on
the simple graph of every instance of the manifest.
