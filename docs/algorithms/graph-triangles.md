# Triangles, clustering and transitivity

Maturity: preview. The module is `campion_graph::triangles`, reached through the facade
as `campion::graph::triangles`, and its id in run records is `graph.triangles`. Python
reaches it as `campion.graph.triangle_counts` and `campion.graph.clustering`, and C++ as
`campion::graph::triangle_counts` and `campion::graph::clustering`.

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
status: Feasible
summary: 1
assignment: 1 1 0 1
```

`campion graph triangles` reads a DIMACS `p edge` file, a whitespace edge list, a Matrix
Market coordinate file or a METIS graph, which may be compressed as `.gz`, `.xz` or
`.zst`, and ignores each edge's weight. A `p` line or a `%%MatrixMarket` banner decides
the layout, whatever the extension. Otherwise the extension does: `.txt`, `.edges`, `.el`
and `.tsv` are edge lists, `.graph` and `.metis` are METIS and `.mtx` is Matrix Market,
and any other extension is an error. `campion_graph::formats` documents the layouts. An
edge list's nodes are its ids in ascending order. The `summary` line is the number of triangles, a summary, because
the problem has no objective. The `assignment` line gives the number of triangles that
hold each node. Here nodes 0, 1 and 3 form a triangle through a parallel edge, and node
2 has only a self-loop.

`--json` prints the run record instead of the summary, and `--help` lists the exit
codes. An instance that cannot be read prints an error and exits with code 1. The cost
is a summary, so the status is always feasible, never optimal or infeasible, and the
record has no bound. `statistics.nodes` is zero, because it does not search.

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

## Python

`campion.graph.triangle_counts` and `campion.graph.clustering` take a `Graph` or a
`Digraph` and give the answers of the Rust functions, on the simple graph underneath it,
so a `Digraph` counts as its underlying undirected graph. This is the instance of the Rust
example:

```python
from campion import graph

# A triangle 0, 1, 2 with a pendant node 3 on node 0, a parallel edge and a loop.
triangle = graph.Graph(4, [0, 1, 2, 0, 1, 3], [1, 2, 0, 3, 0, 3])

counts = graph.triangle_counts(triangle)
print(counts.per_node, counts.total)

clustering = graph.clustering(triangle)
print(*clustering.local, clustering.transitivity, clustering.average)

# A directed cycle counts as the triangle underneath it.
cycle = graph.Digraph(3, [0, 1, 2], [1, 2, 0])
print(graph.triangle_counts(cycle).total)
```

```text
[1 1 1 0] 1
1/3 1 1 0 3/5 0.5833333333333333
1
```

A `TriangleCounts` holds `per_node` as a read-only `int64` array and `total` as an `int`.
A `Clustering` holds `local`, a tuple with each node's coefficient, and `transitivity`, as
`fractions.Fraction` values, whose integers have no fixed width, so Rust's exact `i128`
ratios arrive whole. `average` is the same `float` as Rust's. The results match Rust's
exactly. Python has no checker, so to check a result, use the Rust oracles. Each solve
releases the GIL and runs to completion, so Ctrl-C has no effect until it returns.

## C++

`campion::graph::triangle_counts` and `campion::graph::clustering` take a `Graph` or a
`Digraph` and give the answers of the Rust functions, on the simple graph underneath it,
so a `Digraph` counts as its underlying undirected graph. This is the instance of the Rust
example:

```cpp
#include <campion/graph/Clustering.hpp>
#include <campion/graph/Digraph.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/graph/Ratio.hpp>
#include <campion/graph/TriangleCounts.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

// A triangle 0, 1, 2 with a pendant node 3 on node 0, a parallel edge and a loop.
const std::array<uint32_t, 6> sources{0, 1, 2, 0, 1, 3};
const std::array<uint32_t, 6> targets{1, 2, 0, 3, 0, 3};
auto triangle = graph::Graph::create(4, sources, targets).ok().value();

auto counts = graph::triangle_counts(*triangle).ok().value();
// counts->per_node() holds 1, 1, 1 and 0, and counts->total() is 1.

auto clustering = graph::clustering(*triangle).ok().value();
// clustering->local_numerators() holds 1, 1, 1 and 0, and local_denominators() holds
// 3, 1, 1 and 1. clustering->transitivity() is 3 over 5, and average() is Rust's mean
// of the rounded local values, 0.58333333333333326, one ulp below 7.0 / 12.0.

// A directed cycle counts as the triangle underneath it.
const std::array<uint32_t, 3> heads{0, 1, 2};
const std::array<uint32_t, 3> tails{1, 2, 0};
auto cycle = graph::Digraph::create(3, heads, tails).ok().value();
// graph::triangle_counts(*cycle).ok().value()->total() is 1.
```

A `TriangleCounts` holds `per_node()`, a span of `uint64_t`, and `total()`, a `uint64_t`.
A `Clustering` holds each node's coefficient as `local_numerators()[v]` over
`local_denominators()[v]`, spans of `int64_t`, and `transitivity()`, a `Ratio` with
`int64_t` fields `numerator` and `denominator`. Each ratio is Rust's, in lowest terms with
a positive denominator: a simple graph has fewer than 2^61 connected triples, so every
part of Rust's `i128` ratios fits in an `int64_t` exactly. `average()` is the same
`double` as Rust's. The spans live as long as their result does. The results match Rust's
exactly. C++ has no checker, so to check a result, use the Rust oracles. Each call returns
an error result only as `MeasureError::Panic`, when Campion panicked, which is a bug.
`Graph::create` and `Digraph::create` refuse their input with the `GraphError` values
that [Kruskal's page](graph-kruskal.md#c) lists. Each solve runs to completion.

## Measured results

These figures come from `benchmarks/graph-triangles.toml` and
`benchmarks/graph-triangles-public.toml`, which have a 60-second time limit. They were measured at commit `01719130` on an Apple M1 Max with 10 logical
cores and 64 GiB of memory, running macOS. The time is that of the solve alone, from one
run of each instance. To reproduce them, run this from a clean checkout. The output is
evidence, so it is not committed.

```sh
just bench benchmarks/graph-triangles.toml > target/graph-triangles.jsonl
just bench benchmarks/graph-triangles-public.toml > target/graph-triangles-public.jsonl
```

| Instance | Nodes | Edges | Triangles | Microseconds |
|---|---:|---:|---:|---:|
| `gnm-16-1.dimacs` | 16 | 64 | 93 | 41 |
| `ring-of-cliques-800x5-1.dimacs` | 4,000 | 9,600 | 8,257 | 16,437 |
| `gnm-50000-1.dimacs` | 50,000 | 400,000 | 670 | 263,972 |
| `ca-GrQc.txt.gz` | 5,242 | 14,496 | 48,260 | 1,200 |
| `ca-HepTh.txt.gz` | 9,877 | 25,998 | 28,339 | 7,746 |
| `facebook_combined.txt.gz` | 4,039 | 88,234 | 1,612,010 | 126,274 |

All six runs finished with an optimal outcome, matching the known count, and no
contradiction.

`benchmarks/graph-triangles.toml` holds a dense random graph of 16 nodes, a ring of 800
cliques of five nodes, and a sparse random graph of 50,000 nodes. The first entry's count
comes from the oracle, and the other two are regression values, the solver's own results,
which the manifest test confirms node by node with the node iterator.
`benchmarks/graph-triangles-public.toml` names three SNAP graphs, the ca-GrQc and
ca-HepTh collaboration networks and the combined Facebook ego networks, as gzipped edge
lists. campion-bench fetches them into its cache and checks their checksums; they are
never committed. Their counts are NetworkX's. The edge counts of the SNAP graphs are
those of their simple graphs, as SNAP's pages give them.

`just crosscheck` compares the total and every node's count with NetworkX's `triangles`
on the instances of both manifests, reading and decompressing the public files itself, and the clustering, average clustering and transitivity from
`campion graph statistics` with NetworkX's `clustering`, `average_clustering` and
`transitivity` on every `p edge` instance.

### Preparation and counting

The runner's time includes building the `SimpleGraph`, which `count` needs.
`crates/campion-graph/tests/preparation_timing.rs` times that preparation apart from
the counting, which runs on a prebuilt `SimpleGraph` in a `TriangleWorkspace` warmed by
one earlier solve. It was run at commit `7f19280`, with the test added, in release mode
on the machine above, while other builds held its 1-minute load average between 230 and
510 on its 10 cores. Each figure is the median, in microseconds, of the medians of eight
runs of 11 timings each, with the fastest timing in brackets. The SNAP files were
decompressed first.

| Instance | Building the simple graph | Counting |
|---|---:|---:|
| `gnm-50000-1.dimacs` | 4,933 (3,454) | 114,471 (35,620) |
| `ca-GrQc.txt.gz` | 219 (196) | 883 (866) |
| `ca-HepTh.txt.gz` | 387 (349) | 1,588 (1,572) |
| `facebook_combined.txt.gz` | 639 (618) | 28,924 (24,129) |

Under that load, the counting on `gnm-50000-1.dimacs` took between 37 and 267
milliseconds as the median of a run, so its absolute times are not reliable; the
fastest timings are the least disturbed. By those, building the simple graph costs a
tenth of the counting on `gnm-50000-1.dimacs`, under 3% on the Facebook graph, and 22
to 23% on the collaboration networks, where it takes 0.2 to 0.4 milliseconds. It makes
56 to 73 allocations, the regrowth of its four arrays. Preparation does not dominate,
so the builder keeps its layout and the runner its timer: pre-sizing the arrays would
remove only those reallocations, from a step that is at most a tenth of the counting on
the large graph. In three runs of the manifests at the same commit and
load, the runner reported 41 to 65 milliseconds for `gnm-50000-1.dimacs` and 25 to 35
milliseconds for the Facebook graph. The table above gives 263,972 µs for
`gnm-50000-1.dimacs`; the algorithm's code has not changed since that table's commit,
and these runs did not reproduce that figure, so the table's time for this graph is out
of date.
