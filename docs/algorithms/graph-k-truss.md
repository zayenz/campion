# k-truss decomposition

Maturity: preview. The module is `campion_graph::truss`, reached through the facade as
`campion::graph::truss`, and its id in run records is `graph.k_truss`. Python reaches it
as `campion.graph.truss_decomposition`, and C++ as `campion::graph::truss_decomposition`.

## What it does

The support of a pair of adjacent nodes is the number of triangles that hold it. The
k-truss, for k of two or more, is the largest subgraph in which every pair has support at
least k − 2 inside the subgraph. A pair's truss number is the largest k whose k-truss
holds it, so a pair in no triangle has truss number 2.

- `truss::truss_decomposition` returns a `TrussDecomposition`:
  - `truss_numbers`, each input edge's truss number, or `None` for a self-loop;
  - `order`, each distinct pair once, lower node first, in the order the peeling removed
    them, along which truss numbers never fall;
  - `max_truss`, the largest truss number, or 0 for a graph with no pair.
- `truss::TrussWorkspace` decomposes like `truss_decomposition`, and keeps its buffers
  between solves, so a warm workspace repeats a solve on a graph no larger without
  allocating.
- `truss::Instance::check_decomposition` checks a claimed decomposition from the graph
  alone, and returns a `Violation` that names what fails.

## Graph semantics

The decomposition takes a `SimpleGraph`, the simple graph underneath a multigraph, as
NetworkX's `k_truss` sees it. Parallel edges are one pair, and each takes the pair's
truss number. A self-loop is no pair and has no truss number. On a `Digraph`,
`SimpleGraph::underlying` forgets each edge's direction, so opposite edges are one pair
too. Truss numbers depend only on which pairs are joined, so relabelling the nodes or
permuting the edges leaves each edge's number unchanged.

## Range

A pair's support is below the node count, so every truss number fits in a `u32`. The run
record's cost is the largest truss number as an `i64`, which always holds it.

## The algorithm

Wang and Cheng's peeling (Truss decomposition in massive networks, PVLDB 5(9), 2012,
<https://arxiv.org/abs/1205.6693>). It finds each pair's support by intersecting the
sorted neighbour lists of its ends, then removes the pairs in non-decreasing support with
the crate's `BucketQueue`. A removed pair's truss number is its support then plus two.
Each triangle it closes with two pairs still present loses it, so the support of those
two falls by one, never below that of the removed pair. Intersecting lists takes
O(d(u) + d(v)) time per pair uv, so the peeling takes O(Σ d(u)²) time.

## The certificate and the checker

The certificate is the peeling order. The checker shares nothing with the peeling, and
proves the truss numbers from two conditions:

- Each pair of truss number k has support at least k − 2 among the pairs numbered k or
  more, so each k-truss claimed is one, and no number is too high.
- Truss numbers never fall along the order, and each pair has support at most its truss
  number minus two among itself and the pairs after it. The first pair of a true k-truss
  in the order would otherwise have support k − 2 when it went, so no number is too low.

It also confirms that parallel edges share a number, that self-loops have none, and that
the largest truss number is the claimed one. It refuses a correct numbering in an order
along which truss numbers fall.

## The oracle

`campion_graph::brute_force::truss_numbers` works from the definition: for each k from 3
up, it deletes every pair in fewer than k − 2 triangles among the pairs left, again and
again until none is, and gives the pairs left truss number k.

## Command line

```sh
cargo run --release -p campion-cli -- graph k-truss crates/campion-graph/tests/fixtures/tiny-edge.dimacs
```

```text
status: Feasible
summary: 3
assignment: 3 3 0 3 3 1 3 0 3 0 1
```

`campion graph k-truss` reads the same layouts as `campion graph triangles`: a DIMACS
`p edge` file, a whitespace edge list, a Matrix Market coordinate file or a METIS graph,
which may be compressed as `.gz`, `.xz` or `.zst`, and ignores each edge's weight. The
`summary` line is the largest truss number, a summary, because the problem has no
objective. The `assignment` line gives each edge's truss number in the file's order,
with 0 for a self-loop, and then the peeling order, two numbers for each pair, its lower
and its higher node, counting nodes from zero. Here nodes 0, 1 and 3 form a triangle
through a parallel edge, and node 2 has only a self-loop.

`--json` prints the run record instead of the summary, and `--help` lists the exit
codes. An instance that cannot be read prints an error and exits with code 1. The cost
is a summary, so the status is always feasible, never optimal or infeasible, and the
record has no bound. `statistics.nodes` is zero, because it does not search.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`graph` feature.

```rust
use campion_graph::truss::{Instance, truss_decomposition};
use campion_graph::{Digraph, Graph, SimpleGraph};

// A triangle 0, 1, 2 with a pendant node 3 on node 0, a parallel edge and a loop.
let graph = Graph::from_edges(4, &[0, 1, 2, 0, 1, 3], &[1, 2, 0, 3, 0, 3])?;
let simple = SimpleGraph::new(&graph);

let truss = truss_decomposition(&simple);
assert_eq!(truss.truss_numbers, [Some(3), Some(3), Some(3), Some(2), Some(3), None]);
assert_eq!(truss.max_truss, 3);
let checked = Instance::new(&simple).check_decomposition(&truss.truss_numbers, &truss.order, truss.max_truss);
assert_eq!(checked, Ok(()));

// A directed cycle is the triangle underneath it.
let cycle = Digraph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
assert_eq!(truss_decomposition(&SimpleGraph::underlying(&cycle)).max_truss, 3);
```

## Python

`campion.graph.truss_decomposition` takes a `Graph` or a `Digraph` and gives the answer of
the Rust function, on the simple graph underneath it, so a `Digraph` decomposes as its
underlying undirected graph. This is the instance of the Rust example:

```python
from campion import graph

# A triangle 0, 1, 2 with a pendant node 3 on node 0, a parallel edge and a loop.
triangle = graph.Graph(4, [0, 1, 2, 0, 1, 3], [1, 2, 0, 3, 0, 3])

truss = graph.truss_decomposition(triangle)
print(truss.truss_numbers, truss.max_truss)
print(truss.order.tolist())

# A directed cycle is the triangle underneath it.
cycle = graph.Digraph(3, [0, 1, 2], [1, 2, 0])
print(graph.truss_decomposition(cycle).max_truss)
```

```text
[ 3  3  3  2  3 -1] 3
[[0, 3], [1, 2], [0, 2], [0, 1]]
3
```

A `TrussDecomposition` holds `truss_numbers`, one per edge with -1 for a self-loop where
Rust has `None`, and `order`, of shape `(k, 2)` with a row per pair, lower node first, both
as read-only `int64` arrays, and `max_truss` as an `int`. The results match Rust's
exactly. Python has no checker, so to check a result, use the Rust one. The solve releases
the GIL and runs to completion, so Ctrl-C has no effect until it returns.

## C++

`campion::graph::truss_decomposition` takes a `Graph` or a `Digraph` and gives the answer
of the Rust function, on the simple graph underneath it, so a `Digraph` decomposes as its
underlying undirected graph. This is the instance of the Rust example:

```cpp
#include <campion/graph/Digraph.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/graph/TrussDecomposition.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

// A triangle 0, 1, 2 with a pendant node 3 on node 0, a parallel edge and a loop.
const std::array<uint32_t, 6> sources{0, 1, 2, 0, 1, 3};
const std::array<uint32_t, 6> targets{1, 2, 0, 3, 0, 3};
auto triangle = graph::Graph::create(4, sources, targets).ok().value();

auto truss = graph::truss_decomposition(*triangle).ok().value();
// truss->truss_numbers() holds 3, 3, 3, 2, 3 and -1, truss->order() holds the pairs
// 0-3, 1-2, 0-2 and 0-1 as 0, 3, 1, 2, 0, 2, 0, 1, and truss->max_truss() is 3.

// A directed cycle is the triangle underneath it.
const std::array<uint32_t, 3> heads{0, 1, 2};
const std::array<uint32_t, 3> tails{1, 2, 0};
auto cycle = graph::Digraph::create(3, heads, tails).ok().value();
// graph::truss_decomposition(*cycle).ok().value()->max_truss() is 3.
```

A `TrussDecomposition` holds `truss_numbers()`, a span of `int64_t` with one number per
edge and -1 for a self-loop where Rust has `None`, and `order()`, a span of `uint32_t`
with two nodes per pair, lower node first, so pair `i` is `order()[2 * i]` and
`order()[2 * i + 1]`. The spans live as long as the result does. `max_truss()` is a
`uint32_t`. The results match Rust's exactly. C++ has no checker, so to check a result,
use the Rust one. The call returns an error result only as `MeasureError::Panic`, when
Campion panicked, which is a bug. `Graph::create` and `Digraph::create` refuse their input
with the `GraphError` values that [Kruskal's page](graph-kruskal.md#c) lists. The solve
runs to completion.

## Measured results

These figures come from `benchmarks/graph-k-truss.toml`, which has a 60-second time
limit. They were measured at commit `01719130` on an Apple M1 Max with 10 logical
cores and 64 GiB of memory, running macOS. The time is that of the solve alone, from one
run of each instance. To reproduce them, run this from a clean checkout. The output is
evidence, so it is not committed.

```sh
just bench benchmarks/graph-k-truss.toml > target/graph-k-truss.jsonl
```

| Instance | Nodes | Edges | Largest truss number | Microseconds |
|---|---:|---:|---:|---:|
| `gnm-16-1.dimacs` | 16 | 64 | 5 | 76 |
| `ring-of-cliques-800x5-1.dimacs` | 4,000 | 9,600 | 5 | 970 |
| `gnm-50000-1.dimacs` | 50,000 | 400,000 | 3 | 1,553,120 |

All three runs finished with an optimal outcome, matching the known value, and no
contradiction.

The manifest holds the instances of the triangles manifest: a dense random graph of 16
nodes, a ring of 800 cliques of five nodes, and a sparse random graph of 50,000 nodes.
The first entry's largest truss number comes from the oracle, and the other two are
regression values, the solver's own results, which the manifest test confirms with the
checker.

`just crosscheck` compares, for each k from 2 to one past the largest truss number, the
number of edges in the k-truss with NetworkX's `k_truss` on the simple graph.

### Preparation and peeling

The runner's time includes building the `SimpleGraph`, which `truss_decomposition`
needs. `crates/campion-graph/tests/preparation_timing.rs` times that preparation apart
from the decomposition, which runs on a prebuilt `SimpleGraph` in a `TrussWorkspace`
warmed by one earlier solve. It was run at commit `7f19280`, with the test added, in
release mode on the machine above, while other builds held its 1-minute load average
between 230 and 510 on its 10 cores. Each figure is the median, in microseconds, of the
medians of eight runs of 11 timings each, with the fastest timing in brackets. The SNAP
graphs are those of `benchmarks/graph-triangles-public.toml`, decompressed first.

| Instance | Building the simple graph | Decomposition |
|---|---:|---:|
| `gnm-50000-1.dimacs` | 4,933 (3,454) | 632,318 (174,867) |
| `ca-GrQc.txt.gz` | 219 (196) | 3,975 (3,710) |
| `ca-HepTh.txt.gz` | 387 (349) | 7,289 (7,021) |
| `facebook_combined.txt.gz` | 639 (618) | 416,075 (158,724) |

Under that load, the decomposition of `gnm-50000-1.dimacs` took between 178 and 1,088
milliseconds as the median of a run, so its absolute times are not reliable; the fastest
timings are the least disturbed. By those, building the simple graph costs 2% of the
decomposition on `gnm-50000-1.dimacs`, 5% on the collaboration networks and 0.4% on the
Facebook graph. Preparation does not dominate, so the builder keeps its layout and the
runner its timer. The decomposition's own work does: it takes four to seven times as long
as counting the triangles of the same graph, because it intersects each pair's full
neighbour lists twice, once for the supports and once while peeling, where the triangle
count intersects only out-neighbours. In three runs of the manifest at the same commit
and load, the runner reported 209 to 235 milliseconds for `gnm-50000-1.dimacs`. The
table above gives 1,553,120 µs for the same graph; the algorithm's code has not changed
since that table's commit, and these runs did not reproduce that figure, so the table's
time for this graph is out of date.
