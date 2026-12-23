# Yen's k shortest simple paths

Maturity: preview. The module is `campion_path_search::yen`,
reached through the facade as `campion::path_search::yen`, and its id in run records and
`algorithms.toml` is `path-search.yen`. Python reaches it as `campion.path_search.yen`, and
C++ as `campion::path_search::yen`.

## What it does

`yen::shortest_simple_paths` finds the k shortest simple paths between two nodes of a
`Digraph` or a `Graph` with `i64` weights that are not negative. It takes a
`single_source::Instance`, which holds the graph, the weights and the source, a target and
k, and returns up to k `SimplePath`s, each a length and its edge ids from the source to the
target.

A path is a sequence of edges, so parallel edges give different paths. A simple path visits
no node twice, so it never takes a self-loop, nor an undirected edge there and back. An
infinite weight makes its edge absent. Fewer than k simple paths is a normal result and gives
them all, a target the source cannot reach gives none, and a target that is the source gives
the one path with no edge. A query refuses a negative weight and then a target the graph
lacks.

## Order of the paths

The paths come by length, then by the fewest edges, then by their edge ids compared in path
order, which is how `SimplePath` implements `Ord`. The result is the first k simple paths in
that order, so it is a function of the input and a repeated query returns the same paths.
Permuting the edges leaves the lengths unchanged, though it can change which of several paths
of equal length and edge count come first.

The edge count comes before the edge ids because of edges of zero weight. Ordered by edge ids
alone, the first shortest path from a node could start along the lowest edge into a cycle of
zero weight, and a search that follows the lowest tight edge could go round it. Among paths
of one length, the one with the fewest edges has no such cycle.

## The algorithm

Yen's algorithm keeps the paths found so far and an ordered set of candidates, which starts
with a shortest path. Each time it takes the least candidate as the next path, it searches
from each node of that path but the target, the spur node. The part of the path up to the spur
node is the root. The search hides the root's other nodes, so the path stays simple, and the
edge after the root of every path found so far that shares the root, so the candidate is new.
Each search that reaches the target gives a candidate: the root and then the shortest path
from the spur node. The set removes duplicates. After the k-th path it searches no more.

Each spur search runs Dijkstra's algorithm back from the target, on labels of a length and
then an edge count, until the spur node settles, and then walks forward along the lowest edge
whose label is tight. A tight edge brings the edge count down by one, so the walk never
returns to a node, and it gives the least path from the spur node in the order above. Paths
with one root compare as their spur paths do, so Yen's argument for lengths covers the whole
order: for every path not taken yet, the set holds a candidate that comes no later.

The nodes and edges are hidden with two `campion_graph::Mask`s, flipped back after each
search, so the graph is never copied. Each path brings at most n spur searches of
O((n + m) log m) time, so k paths take O(kn(n + m) log m) time.

## Why `i64` only, and the range

The order compares lengths exactly, and on `f64` rounding could order two paths differently
from their exact lengths. On `i64` every sum is exact. The instance applies the range rule of
[Dijkstra's page](path-search-dijkstra.md), which keeps every simple path's length below
L = kW / 2 and every label of a search below L plus the largest weight. The sum of k lengths
can still overflow, and the run record checks it.

## Checking

The k shortest paths have no compact certificate. The tests check each returned path from the
input: it runs from the source to the target along usable edges, visits no node twice, has its
reported length, and no path repeats. The oracle, `brute_force::shortest_simple_paths`,
enumerates every simple path and sorts them by an explicit key, sharing nothing with the
algorithm.

## Testing

Tests compare every pair of nodes with the oracle, path for path in order, on generated
digraphs and undirected graphs with weights from 0 to 3, so ties are common, for k of 1, 4 and
more than every path. A property test does the same on small digraphs with zero, parallel and
infinite edges and self-loops, and another shows that permuting the edges leaves the lengths
unchanged. Unit tests cover the order, a cycle of zero weight, fewer paths than asked, an
unreachable target, the source as target and the refusals.

## Command line

```sh
cargo run --release -p campion-cli -- path-search yen crates/campion-path-search/tests/fixtures/tiny-sp.dimacs --target 3
```

```text
status: Feasible
summary: 17
assignment: 2 0 3 2 0 2 1 1
```

`campion path-search yen` reads a DIMACS `p sp` file and finds k paths, 10 unless `-k` or
`--k` gives another number, since a manifest has no solver parameters. `--source` defaults to
the first node and `--target` to the last, both counted from one, and the run record's solver
configuration holds both and `k`. The assignment lists each path in order as its number of
edges and then its edge ids, counted from zero in file order, so here the paths are edges 0
and 3, edges 0 and 2, and edge 1. The cost is the sum of their lengths, 3 + 5 + 9, a summary
whose overflow is an error, so the status is `Feasible`, also for fewer than k paths. An
unreachable target is `Infeasible`, as is the default target here, node 4, which nothing reaches. A target the file
does not have, a negative weight and weights out of range are errors.

## Rust

```rust
use campion_graph::{Digraph, EdgeId, NodeId};
use campion_path_search::single_source::Instance;
use campion_path_search::yen::shortest_simple_paths;

// Node 0 reaches node 2 directly, or through node 1.
let graph = Digraph::from_edges(3, &[0, 0, 1], &[2, 1, 2])?;
let instance = Instance::directed(&graph, &[5, 1, 1], NodeId::new(0))?;

let paths = shortest_simple_paths(&instance, NodeId::new(2), 3)?;
let lengths: Vec<i64> = paths.iter().map(|path| path.length).collect();
assert_eq!(lengths, [2, 5]);
assert_eq!(paths[0].edges, [EdgeId::new(1), EdgeId::new(2)]);
```

## Python

`campion.path_search.yen` takes a graph, its weights, a source, a target and k. This is the
instance of the Rust example:

```python
from campion import graph, path_search

# Node 0 reaches node 2 directly, or through node 1.
digraph = graph.Digraph(3, [0, 0, 1], [2, 1, 2])

for path in path_search.yen(digraph, [5, 1, 1], 0, 2, 3):
    print(path.length, path.edges)
```

```text
2 [1 2]
5 [0]
```

It returns a list of `SimplePath`s in the order of the Rust result, each with a `length`, an
`int`, and `edges`, a read-only `int64` array. A negative k raises `ValueError`.

The weights must be `int64` in the machine's byte order, as in Rust, so a `float64` array
raises `TypeError`, as does any other dtype. A list becomes the array NumPy gives it, an
infinite weight is `graph.INF`, and node ids count from zero. It takes a `Digraph` or a
`Graph`, and releases the GIL while it searches. Everything that Rust refuses raises
`ValueError`, as do a node id outside 32 bits and an array that is not one-dimensional.

## C++

`campion::path_search::yen` takes a graph, its weights, a source, a target and k. This is the
instance of the Rust example:

```cpp
#include <campion/graph/Digraph.hpp>
#include <campion/path_search/SimplePaths.hpp>
#include <campion/path_search/free_functions.hpp>

namespace graph = campion::graph;
namespace path_search = campion::path_search;

// Node 0 reaches node 2 directly, or through node 1.
const std::array<uint32_t, 3> sources{0, 0, 1};
const std::array<uint32_t, 3> targets{2, 1, 2};
const std::array<int64_t, 3> weights{5, 1, 1};

auto digraph = graph::Digraph::create(3, sources, targets).ok().value();
auto paths = path_search::yen(*digraph, weights, 0, 2, 3).ok().value();
// paths->lengths() holds 2 and 5, paths->edges() holds 1, 2 and 0, and
// paths->offsets() holds 0, 2 and 3.
```

It returns the paths in the order of the Rust result, flattened into `SimplePaths`. Path i
has the length `lengths()[i]` and the edges `edges()[offsets()[i]]` up to, but not
including, `edges()[offsets()[i + 1]]`, as `uint32_t` ids from the source to the target.
`offsets()` has one entry more than there are paths, so a target the source cannot reach
gives no length and the offsets 0 alone. The results match Rust's exactly.

The weights must be an `int64_t` span, as in Rust, and an infinite weight is `graph::INF`.
Node ids count from zero, and it takes the `Digraph` or the `Graph` of `campion/graph`. Each
refusal is an error result rather than an exception, a `path_search::PathError`:

- `WeightCount`: the weight span does not have one weight per edge.
- `NegativeWeight`: a weight is below zero.
- `Overflow`: weights past the [range](#why-i64-only-and-the-range).
- `UnknownSource`: the source is not below the node count.
- `UnknownTarget`: the target is not below the node count.
- `Panic`: Campion panicked, which is a bug.

`Digraph::create` and `Graph::create` refuse their input with the `GraphError` values that
[Kruskal's page](graph-kruskal.md#c) lists. A solve runs to completion.

## Measured results

These figures come from `benchmarks/path-search-yen.toml`, which has a 60-second time
limit. They were measured at commit `69cbe109` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is evidence, so it
is not committed.

```sh
just bench benchmarks/path-search-yen.toml > target/path-search-yen.jsonl
```

| Instance | Nodes | Sum of ten lengths | Microseconds |
|---|---:|---:|---:|
| `grid-digraph-4x4-1.dimacs` | 16 | 22,756 | 133.792 |
| `grid-digraph-20x20-1.dimacs` | 400 | 90,005 | 6,279.75 |
| `grid-digraph-50x50-1.dimacs` | 2,500 | 230,915 | 152,593.792 |

All three runs finished with an optimal outcome and no contradiction, and each matched its
known value: the oracle's result for the smallest and Yen's own results for the other two.
Every known value is a regression value, because the cost is a summary.

`benchmarks/path-search-yen.toml` holds three generated grids of 4 × 4, 20 × 20 and 50 × 50
nodes whose arcs run both ways, with weights from 1 to 1000. Each run finds ten paths from the
first node to the last, and records the sum of their lengths. The manifest test checks every
recorded path from the input, the first against a checked Dijkstra solve, and all ten against
the oracle where it fits.

## References

- J. Y. Yen, Finding the k shortest loopless paths in a network, Management Science 17(11),
  1971.
