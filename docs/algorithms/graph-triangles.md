# Triangles, clustering and transitivity

Maturity: on its way to preview. The module is `campion_graph::triangles`, which is its
final path, and its id in run records is `graph.triangles`. A later task records its
benchmark results and adds its registry entry, so `algorithms.toml` does not list it yet.
The facade reaches it as `campion::graph::triangles`. It has no Python or C++ interface
yet.

## What it does

A triangle is three nodes, each adjacent to the other two.

- `triangles::count` returns a `TriangleCounts`: `per_node`, the number of triangles that
  hold each node, and `total`, the number of triangles. Both are exact `u64` counts.
- `triangles::clustering` returns a `Clustering`:
  - `local`, each node's local clustering coefficient, the number of edges among its
    neighbours over the number of pairs of them, `T(v) / C(d, 2)`. A node of degree
    below two has clustering zero, as in NetworkX.
  - `average`, the mean of the local values, zero for a graph with no nodes.
  - `transitivity`, three times the number of triangles over the number of connected
    triples, `Σ C(d, 2)`, zero for a graph with no connected triple.
- `triangles::TriangleWorkspace` counts like `count`, and keeps its buffers between
  solves, so a warm workspace repeats a solve on a graph no larger without allocating.

Local clustering and transitivity are exact `Ratio`s with an `f64` convenience. The
average is an `f64`, because an exact sum would need an unbounded denominator: it adds
each exact local value as an `f64` in node-id order and divides by the node count.

## Graph semantics

Every measure takes a `SimpleGraph`, the simple graph underneath a multigraph, so a
self-loop adds nothing and parallel edges count once, as in NetworkX. On a `Digraph`,
`SimpleGraph::underlying` forgets each edge's direction, so the measures see the
underlying undirected simple graph, and opposite edges count once.

## Range

A simple graph has fewer than 2^31 edges, so a node is in at most `C(d, 2) < 2^63`
triangles and a graph in fewer than 2^47. Every count fits in a `u64`, so none can
overflow. The number of connected triples is below 2^95, so transitivity is computed in
`i128`. The run record's cost is an `i64`, and a total that does not fit a finite `i64`
cost is an error, never a wrapped value; the library result keeps the full count.

## The algorithms

`count` runs the edge iterator with degree orientation, as Ortmann and Brandes describe
it (Triangle listing algorithms: back from the diversion, ALENEX 2014). Each edge is
oriented from the end with the lower (degree, id) to the higher, and each node keeps its
out-neighbours in ascending id order. For each oriented edge `uv`, the common
out-neighbours of `u` and `v` close the triangles in which `u` comes lowest and `v`
second, so each triangle is found once. It takes O(m·√m) time and O(n + m) space.

`count_by_node_iterator` is the crate's second algorithm, for cross-checking. It marks
each node's neighbours and counts the edges among them, in O(Σ d²) time.

## The oracles

`campion_graph::brute_force::triangle_counts` tries every triple of nodes, in O(n³)
time. `brute_force::local_clustering` and `brute_force::transitivity` compute from the
definitions, by enumerating each node's pairs of neighbours.

## Command line

```sh
cargo run --release -p campion-cli -- graph triangles crates/campion-graph/tests/fixtures/tiny-edge.dimacs
```

```text
status: Optimal
cost: 1
assignment: 1 1 0 1
```

`campion graph triangles` reads a DIMACS `p edge` file, a whitespace edge list, a Matrix
Market coordinate file or a METIS graph, which may be compressed as `.gz`, `.xz` or
`.zst`, and ignores each edge's weight. A `p` line or a `%%MatrixMarket` banner decides
the layout, whatever the extension. Otherwise the extension does: `.txt`, `.edges`, `.el`
and `.tsv` are edge lists, `.graph` and `.metis` are METIS and `.mtx` is Matrix Market,
and any other extension is an error. `campion_graph::formats` documents the layouts. An
edge list's nodes are its ids in ascending order. The `cost` line is the number of triangles, a summary, because
the problem has no objective. The `assignment` line gives the number of triangles that
hold each node. Here nodes 0, 1 and 3 form a triangle through a parallel edge, and node
2 has only a self-loop.

`--json` prints the run record instead of the summary, and `--help` lists the exit
codes. An instance that cannot be read prints an error and exits with code 1. The
outcome is always optimal, never infeasible, and `statistics.nodes` is zero, because it
does not search.

`campion graph statistics` prints each node's clustering, the average clustering and the
transitivity beside the degree statistics, with `--json` giving each ratio as its
numerator, denominator and value.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`graph` feature.

```rust
use campion_graph::triangles::{self, count};
use campion_graph::{Digraph, Graph, Ratio, SimpleGraph};

// A triangle 0, 1, 2 with a pendant node 3 on node 0, a parallel edge and a loop.
let graph = Graph::from_edges(4, &[0, 1, 2, 0, 1, 3], &[1, 2, 0, 3, 0, 3])?;
let simple = SimpleGraph::new(&graph);

let counts = count(&simple);
assert_eq!(counts.per_node, [1, 1, 1, 0]);
assert_eq!(counts.total, 1);

let clustering = triangles::clustering(&simple);
assert_eq!(clustering.local[0], Ratio::new(1, 3).unwrap());
assert_eq!(clustering.transitivity, Ratio::new(3, 5).unwrap());

// A directed cycle counts as the triangle underneath it.
let cycle = Digraph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
assert_eq!(count(&SimpleGraph::underlying(&cycle)).total, 1);
```

## Benchmarks

`benchmarks/graph-triangles.toml` holds a dense random graph of 16 nodes, a ring of 800
cliques of five nodes, and a sparse random graph of 50,000 nodes. The first entry's count
comes from the oracle, and the other two are the solver's own results, which the
manifest test confirms node by node with the node iterator. `benchmarks/graph-triangles-public.toml` names three SNAP graphs, the ca-GrQc and
ca-HepTh collaboration networks and the combined Facebook ego networks, as gzipped edge
lists. campion-bench fetches them into its cache and checks their checksums; they are
never committed. Their counts are NetworkX's. The task that promotes the graph measures
records the figures of both manifests here. To run them:

```sh
just bench benchmarks/graph-triangles.toml > target/graph-triangles.jsonl
just bench benchmarks/graph-triangles-public.toml > target/graph-triangles-public.jsonl
```

`just crosscheck` compares the total and every node's count with NetworkX's `triangles`
on the instances of both manifests, reading and decompressing the public files itself, and the clustering, average clustering and transitivity from
`campion graph statistics` with NetworkX's `clustering`, `average_clustering` and
`transitivity` on every `p edge` instance.
