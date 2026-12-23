# Bidirectional Dijkstra

Maturity: preview. The module is `campion_path_search::bidirectional`, reached through the
facade as `campion::path_search::bidirectional`, and its id in run records and
`algorithms.toml` is `path-search.bidirectional`. Python reaches it as
`campion.path_search.bidirectional_dijkstra`, and C++ as
`campion::path_search::BidirectionalWorkspace`.

## What it does

Bidirectional Dijkstra finds a shortest path between two nodes of a `Digraph` or a `Graph`
with `i64` weights that are not negative, by searching from both ends at once. A
`BidirectionalWorkspace` takes a `single_source::Instance`, which holds the graph, the
weights and the source, and a target. It answers with the distance that Dijkstra's algorithm
gives, or `None` if the target is unreachable, and a shortest path of edge ids. On request,
`write_evidence` writes a potential or an unreachable set for the answer, which
`Instance::check_point_to_point` confirms in linear time.

An infinite weight makes its edge absent. A query from a node to itself has distance zero and
an empty path. Self-loops never shorten a path, and of parallel edges the lightest serves. A
query refuses a negative weight and then a target the graph lacks, and a refused query keeps
the workspace's previous answer.

## The algorithm

One Dijkstra search runs forward from the source and another backward from the target, along
the arcs into each node, each with a 4-ary heap and lazy deletion. Each step settles a node of
the side whose least distance is smaller, the forward side on ties. Whenever a node's distance
on one side improves and the other side has reached it, the sum of its two distances is a
candidate, and the least candidate is the best so far. The search stops once the two least
distances add up to no less than the best, or one side runs out of nodes, and the best is then
the distance. This is the stopping rule of Goldberg and Harrelson. It takes O((n + m) log m)
time in the worst case.

The path joins the forward search's path from the source to the best node and the backward
search's path from there to the target, so its weight is the distance. The two halves share no
node but the best one, even with zero weights, so the path is simple: a node on both halves
would have had both its labels set before the best node's last one, and its sum, the distance
too, would have become the best, which only a strictly smaller sum replaces.

The contraction hierarchy's query is bidirectional too, but searches only towards nodes of
higher rank, so each side may stop on its own. Here every node is open to both sides, which
is why the stopping rule adds the two least distances.

## Ties and determinism

The step order is fixed, heaps break ties by node id, and the best node changes only for a
strictly better sum, so a repeated query returns the same path. Among tied shortest paths the
one returned can differ from Dijkstra's, but the distance is the same.

## The workspace

The workspace resets only the nodes its last query reached, so a query that stops early costs
no more than the part of the graph it searched. Once it has answered a query, a query on a
graph with no more nodes and no more arcs allocates nothing.

## Why `i64` only, and the range

A query adds the distances of its two searches, so it groups the additions of a path
differently from Dijkstra, which adds in path order. On `f64` rounding could make a distance
differ from Dijkstra's, and from its own path's sum, so an answer could fail its own check.
On `i64` every sum is exact. The instance applies the range rule of
[Dijkstra's page](path-search-dijkstra.md): with W the largest finite weight and k 4n rounded
up to a power of two, kW must be below `i64::MAX`. Each side drops any tentative distance
above L = kW / 2, which no shortest distance exceeds, so two distances sum to at most kW.

## Checking

After a query, `BidirectionalWorkspace::write_evidence` writes the evidence for the answer
into a caller's `PointToPointEvidence`, in O(n) time. A query does not compute it, and once
the evidence has held the same kind for as many nodes, a write allocates nothing.

- For a distance D the evidence is a potential. The query stopped when the least keys m_f and
  m_b of the two heaps added up to at least D, an empty heap counting as infinite. The
  workspace splits D into a = min(m_f, D) and b = D − a, so a ≤ m_f and b ≤ m_b. A node whose
  forward distance d_f(v) is below a gets d_f(v), a node whose backward distance d_b(v) is
  below b gets D − d_b(v), and every other node gets a. No node is in both groups, since its
  two distances would add up to less than D. The bounds are strict because with zero weights
  a node can lie exactly a from the source and b from the target. The source gets 0 and the
  target D, and a case analysis of every arc, using that both groups were expanded with exact
  distances and that no path from the source to the target is shorter than D, gives
  p(v) ≤ p(u) + w.
- For an unreachable target one heap ran empty. If the forward one did, the evidence is the
  set of nodes the forward side reached. Otherwise it is the set of nodes the backward side
  did not reach. Either set holds the source, not the target, and no arc of finite weight
  leaves it. With a distance, neither heap is empty at the stop, so an exhausted side arises
  only for an unreachable target.

`single_source::Instance::check_point_to_point` confirms the answer from the input alone, in
O(n + m) time, without a search. With a distance, it requires a simple path of finite-weight
edges from the source to the target whose weights sum to the distance, a potential whose
target value minus source value is the distance, and p(v) − p(u) ≤ w on every arc of finite
weight, both ways for an edge of a `Graph`. Summed along any path from the source to the
target, those inequalities show that no path is shorter. With `None`, it requires an empty
path and a set that holds the source, not the target, and that no arc of finite weight
leaves. It computes in `i128`, so no value of a potential can overflow it. The module
documentation of `bidirectional` and `single_source` gives the full proofs.

`contraction_hierarchy::check_query` remains the hierarchy's cross-check against a Dijkstra
solve.

## Testing

Tests compare every distance with Dijkstra's on generated grid digraphs, random digraphs and
undirected graphs, every pair on small graphs and sampled pairs on larger ones, and pass each
answer and its evidence through `check_point_to_point`. Property tests cover small digraphs
and undirected graphs with zero, parallel and infinite edges and self-loops, and another shows
that permuting the edges leaves every distance unchanged. Hand-made graphs cover zero weights,
a query from a node to itself, an unreachable target found by an exhausted forward side and
by an exhausted backward side, and the check's refusal of a tampered distance, path,
potential and unreachable set. A counting allocator shows that a warm workspace answers and
writes its evidence without allocating.

## Command line

```sh
cargo run --release -p campion-cli -- path-search point-to-point crates/campion-path-search/tests/fixtures/tiny-sp.dimacs --target 3
```

```text
status: Optimal
cost: 3
assignment: 0 3
```

`campion path-search point-to-point` reads a DIMACS `p sp` file and answers one query by
bidirectional Dijkstra, its default `--algorithm`. `--source` defaults to the first node and
`--target` to the last, both counted from one, and the run record's solver configuration
holds both. The cost is the distance and the assignment lists the path's edge ids, counted
from zero in file order. An unreachable target is `Infeasible`, as is the default target
here, node 4, which nothing reaches. A target the file does not have, a negative weight and
weights out of range are errors.

## Rust

```rust
use campion_graph::{Digraph, EdgeId, NodeId};
use campion_path_search::bidirectional::BidirectionalWorkspace;
use campion_path_search::single_source::{Instance, PointToPointEvidence};

// The direct arc 0 → 2 is heavier than the way through node 1.
let graph = Digraph::from_edges(3, &[0, 0, 1], &[2, 1, 2])?;
let instance = Instance::directed(&graph, &[10, 1, 1], NodeId::new(0))?;

let mut workspace = BidirectionalWorkspace::new();
workspace.query(&instance, NodeId::new(2))?;
assert_eq!(workspace.distance(), Some(2));
assert_eq!(workspace.path(), [EdgeId::new(1), EdgeId::new(2)]);

let mut evidence = PointToPointEvidence::default();
workspace.write_evidence(&mut evidence);
assert_eq!(
    instance.check_point_to_point(NodeId::new(2), workspace.distance(), workspace.path(), &evidence),
    Ok(())
);
```

## Python

`campion.path_search.bidirectional_dijkstra` takes a graph, its weights, a source and a
target. This is the instance of the Rust example:

```python
from campion import graph, path_search

# The direct arc 0 → 2 is heavier than the way through node 1.
digraph = graph.Digraph(3, [0, 0, 1], [2, 1, 2])

route = path_search.bidirectional_dijkstra(digraph, [10, 1, 1], 0, 2)
print(route.distance, route.edges)
```

```text
2 [1 2]
```

It returns a `Route`, as a contraction hierarchy's query does, whose `distance` is an `int`
and whose `edges` are a read-only `int64` array, or `None` if the source cannot reach the
target. Each call makes a fresh workspace.

The weights must be `int64` in the machine's byte order, as in Rust, so a `float64` array
raises `TypeError`, as does any other dtype. A list becomes the array NumPy gives it, an
infinite weight is `graph.INF`, and node ids count from zero. It takes a `Digraph` or a
`Graph`, and releases the GIL while it searches. Everything that Rust refuses raises
`ValueError`, as do a node id outside 32 bits and an array that is not one-dimensional.

## C++

`campion::path_search::BidirectionalWorkspace` answers a query of a graph, its weights, a
source and a target. This is the instance of the Rust example:

```cpp
#include <campion/graph/Digraph.hpp>
#include <campion/path_search/BidirectionalWorkspace.hpp>

namespace graph = campion::graph;
namespace path_search = campion::path_search;

// The direct arc 0 → 2 is heavier than the way through node 1.
const std::array<uint32_t, 3> sources{0, 0, 1};
const std::array<uint32_t, 3> targets{2, 1, 2};
const std::array<int64_t, 3> weights{10, 1, 1};

auto digraph = graph::Digraph::create(3, sources, targets).ok().value();
auto workspace = path_search::BidirectionalWorkspace::create();

auto status = workspace->query(*digraph, weights, 0, 2).ok().value();
// status is QueryStatus::Reached, workspace->distance() is 2, and
// workspace->path() holds 1 and 2.
```

The weights must be an `int64_t` span, as in Rust, and an infinite weight is `graph::INF`.
Node ids count from zero. `query` takes the `Digraph` or the `Graph` of `campion/graph` and
returns a `QueryStatus`. After `Reached`, `distance()` is the distance and `path()` the edges
of a shortest path, as `uint32_t` ids from the source to the target. After `Unreachable`,
`distance()` is `graph::INF` and `path()` is empty. The span stays valid until the next
query. The workspace is Rust's `BidirectionalWorkspace`: once it has answered a query, a query with no
more nodes and no more arcs to search allocates nothing, and a refusal keeps the previous
answer. The results match Rust's exactly. C++ has no `write_evidence` and no
`check_point_to_point`, so to check a path, use the Rust ones.

Each refusal is an error result rather than an exception, a `path_search::PathError`:

- `WeightCount`: the weight span does not have one weight per edge.
- `NegativeWeight`: a weight is below zero.
- `Overflow`: weights past the [range](#why-i64-only-and-the-range).
- `UnknownSource`: the source is not below the node count.
- `UnknownTarget`: the target is not below the node count.
- `Panic`: Campion panicked, which is a bug. A workspace's answer has no meaning until its
  next query.

`Digraph::create` and `Graph::create` refuse their input with the `GraphError` values that
[Kruskal's page](graph-kruskal.md#c) lists. A query runs to completion.

## Measured results

These figures come from `benchmarks/path-search-bidirectional.toml`, which has a 60-second time
limit. They were measured at commit `69cbe109` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is evidence, so it
is not committed.

```sh
just bench benchmarks/path-search-bidirectional.toml > target/path-search-bidirectional.jsonl
```

| Instance | Nodes | Distance | Microseconds |
|---|---:|---:|---:|
| `grid-digraph-4x4-1.dimacs` | 16 | 1,690 | 50.625 |
| `grid-digraph-30x30-1.dimacs` | 900 | 14,041 | 79.584 |
| `grid-digraph-100x100-1.dimacs` | 10,000 | 45,862 | 992.708 |

All three runs finished with an optimal outcome and no contradiction, and each matched its
known optimum.

`benchmarks/path-search-bidirectional.toml` holds the three generated grids of the
contraction hierarchy's manifest, 4 × 4, 30 × 30 and 100 × 100 nodes whose arcs run both
ways, with weights from 1 to 1000, and the same optima. Each run queries from the first node
to the last. The manifest test checks every result with `check_query` and compares it with the
brute-force oracle where the oracle fits. Where it does not, the test asserts that the path
has more edges than the fewest possible, which a search counting arcs would miss.

The contraction hierarchy's page reports [road network figures](path-search-contraction-hierarchy.md#road-networks)
that include bidirectional Dijkstra on the DIMACS Rome99 and New York graphs.

## References

- I. Pohl, Bi-directional search, Machine Intelligence 6, 1971.
- A. V. Goldberg and C. Harrelson, Computing the shortest path: A* search meets graph theory,
  SODA 2005.
