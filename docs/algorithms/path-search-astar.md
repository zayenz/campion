# A* search

Maturity: preview. The module is `campion_path_search::astar`,
reached through the facade as `campion::path_search::astar`, and its id in run records and
`algorithms.toml` is `path-search.astar`. Python reaches it as `campion.path_search.astar`,
and C++ as `campion::path_search::AStarWorkspace`.

## What it does

A* search finds a shortest path between two nodes of a `Digraph` or a `Graph` with `i64`
weights that are not negative, guided by a heuristic that estimates each node's distance to
the target. An `AStarWorkspace` takes a `single_source::Instance`, which holds the graph, the
weights and the source, a target, and one heuristic value per node. It answers with the
distance that Dijkstra's algorithm gives, or `None` if the target is unreachable, and a
shortest path of edge ids. On request, `write_evidence` writes a potential or an unreachable
set for the answer, which `Instance::check_point_to_point` confirms in linear time.

An infinite weight makes its edge absent. A query from a node to itself has distance zero and
an empty path. Self-loops never shorten a path, and of parallel edges the lightest serves.

## The heuristic

The heuristic must be consistent: h(u) ≤ w(u, v) + h(v) for every arc u → v of finite weight
w, in both directions for an edge of a `Graph`. Every value must be between zero and
2⁶² − 1, half of `i64::MAX`. A heuristic of zero everywhere is consistent, and A* is then
Dijkstra's algorithm stopped at the target.

Before it searches, a query checks every arc of the graph, in O(n + m) time, and refuses the
first that breaks consistency with `AStarError::InconsistentHeuristic`, which names the edge,
its tail and its head. The search stops at the target and leaves most arcs unseen, so a
violation on an arc it would never relax is refused too. An admissible heuristic that is not
consistent is refused as well, because A* would then have to settle nodes again.

A query checks, in this order, that no weight is negative, that the target is a node, that
there is one heuristic value per node, that each is in range, and that the heuristic is
consistent. A refused query keeps the workspace's previous answer.

Repeated queries with the same graph, weights and heuristic need the check only once.
`GuidedInstance::new` takes an `Instance` and a heuristic, makes the same checks but the
target's, and holds the two together, so the checked heuristic cannot be paired with other
weights. `AStarWorkspace::query_guided` then searches without checking the heuristic again,
and refuses only a target that is not a node. `GuidedInstance::with_source` changes the source
in constant time. Consistency does not depend on the target, so a guided query may go to any
node, though the search settles fewest nodes toward the one the heuristic estimates.

```rust
use campion_graph::{Digraph, NodeId};
use campion_path_search::astar::{AStarWorkspace, GuidedInstance};
use campion_path_search::single_source::Instance;

// A path 0 → 1 → 2 → 3 and a heavier arc 0 → 3.
let graph = Digraph::from_edges(4, &[0, 1, 2, 0], &[1, 2, 3, 3])?;
let instance = Instance::directed(&graph, &[1, 1, 1, 5], NodeId::new(0))?;
// The number of steps to node 3, checked once.
let guided = GuidedInstance::new(&instance, &[3, 2, 1, 0])?;

let mut workspace = AStarWorkspace::new();
for (source, distance) in [(0, 3), (1, 2), (2, 1)] {
    workspace.query_guided(&guided.with_source(NodeId::new(source)), NodeId::new(3))?;
    assert_eq!(workspace.distance(), Some(distance));
}
```

## The algorithm

A* orders nodes by their distance from the source plus their heuristic value, with a 4-ary
heap and lazy deletion, and stops when the target comes out of the heap. It is Dijkstra's
algorithm on the reduced weights w(u, v) − h(u) + h(v), which consistency makes non-negative,
so a node's distance is final when it first comes out. It takes O((n + m) log m) time in the
worst case, and a heuristic closer to the true distances settles fewer nodes.

## Ties and determinism

Ties in the heap go to the lower node id, each node's arcs are tried in the graph's order,
and a node keeps the first edge that reached its final distance. So a repeated query returns
the same path. Among tied shortest paths the one returned can differ from Dijkstra's, but the
distance is the same.

## The workspace

The workspace resets only the nodes its last query reached, so a query that stops early costs
no more than the part of the graph it searched. Once it has answered a query, a query on a
graph with no more nodes and no more arcs allocates nothing. Neither `GuidedInstance::new` nor
a guided query on a warm workspace allocates.

## Why `i64` only, and the range

A* compares sums of a distance and a heuristic value, so on `f64` rounding could order two
nodes differently from their exact values and settle a node too early. On `i64` every sum is
exact. The instance applies the range rule of [Dijkstra's page](path-search-dijkstra.md):
with W the largest finite weight and k 4n rounded up to a power of two, kW must be below
`i64::MAX`, and L = kW / 2 bounds every shortest distance. A search drops any tentative
distance above L, which is below half of `i64::MAX`, so a distance plus a heuristic value of
at most 2⁶² − 1 stays below `i64::MAX`, which is infinity. The bound on the heuristic does not
depend on the weights.

## Checking

After a query, `AStarWorkspace::write_evidence` takes the query's heuristic again and writes
the evidence for the answer into a caller's `PointToPointEvidence`, in O(n) time. A query does
not compute it, and once the evidence has held the same kind for as many nodes, a write
allocates nothing.

- For a distance D the evidence is a potential. With l(v) a node's label when the search
  stops, infinite where it never reached, and K = D + h(t) the key with which the target t
  left the heap, each node's value is min(l(v), K − h(v)). This is Dijkstra's potential on the
  reduced weights, capped at the target's reduced distance and shifted back by the heuristic.
  The source's value is 0 and the target's is D for any consistent heuristic, h(t) = 0 or not.
  A node the search expanded has its exact distance and relaxed every arc, and every other
  node holds the cap K − h(v), because the target left the heap with the least key.
  Consistency then gives p(v) ≤ p(u) + w on every arc u → v.
- For an unreachable target the evidence is the set of nodes the search reached. Its heap ran
  empty, so it expanded all of them, and every arc of finite weight from the set ends in it.

`single_source::Instance::check_point_to_point` confirms the answer from the input alone, in
O(n + m) time, without a search. With a distance, it requires a simple path of finite-weight
edges from the source to the target whose weights sum to the distance, a potential whose
target value minus source value is the distance, and p(v) − p(u) ≤ w on every arc of finite
weight, both ways for an edge of a `Graph`. Summed along any path from the source to the
target, those inequalities show that no path is shorter. With `None`, it requires an empty
path and a set that holds the source, not the target, and that no arc of finite weight
leaves. It computes in `i128`, so no value of a potential can overflow it. The module
documentation of `astar` and `single_source` gives the full proofs.

`contraction_hierarchy::check_query` remains the hierarchy's cross-check against a Dijkstra
solve.

## Testing

Tests compare every distance with Dijkstra's on generated grid digraphs, random digraphs and
undirected graphs, every pair on small graphs and sampled pairs on larger ones, with the zero
heuristic, with halved distances to the target, with those shifted up by a constant so that
the target's value is not zero, and with the number of grid steps to the target. Each answer
and its evidence pass `check_point_to_point`. Property tests cover small digraphs and
undirected graphs with zero, parallel and infinite edges and self-loops, and another shows
that permuting the edges leaves every distance unchanged. Hand-made graphs cover zero weights,
a query from a node to itself, a heuristic of 2⁶² − 1 on the target, each refusal of a query,
including a violation on an arc the search would never relax, and the check's refusal of a
tampered distance, path, potential and unreachable set. A guided instance refuses an
inconsistent heuristic as a query does, and answers queries from several sources to two
targets with the distances of Dijkstra's algorithm and evidence that passes. A counting
allocator shows that a warm workspace answers, also through a guided instance, and writes its
evidence without allocating.

## Command line

```sh
cargo run --release -p campion-cli -- path-search point-to-point crates/campion-path-search/tests/fixtures/tiny-sp.dimacs --target 3 --algorithm astar
```

```text
status: Optimal
cost: 3
assignment: 0 3
```

`campion path-search point-to-point --algorithm astar` reads a DIMACS `p sp` file and answers
one query. A file has no heuristic, so the command uses the zero heuristic, which the run
record's solver configuration names as `"heuristic": "zero"`. Its time therefore measures
Dijkstra's algorithm stopped at the target, not a guided search. `--source` defaults to the
first node and `--target` to the last, both counted from one. The cost is the distance and the
assignment lists the path's edge ids, counted from zero in file order. An unreachable target
is `Infeasible`, as is the default target here, node 4, which nothing reaches. A target the
file does not have, a negative weight and weights out of range are errors.

## Rust

```rust
use campion_graph::{Digraph, EdgeId, NodeId};
use campion_path_search::astar::AStarWorkspace;
use campion_path_search::single_source::{Instance, PointToPointEvidence};

// The direct arc 0 → 2 is heavier than the way through node 1.
let graph = Digraph::from_edges(3, &[0, 0, 1], &[2, 1, 2])?;
let instance = Instance::directed(&graph, &[10, 1, 1], NodeId::new(0))?;
// A lower bound on each node's distance to node 2.
let heuristic = [2, 1, 0];

let mut workspace = AStarWorkspace::new();
workspace.query(&instance, NodeId::new(2), &heuristic)?;
assert_eq!(workspace.distance(), Some(2));
assert_eq!(workspace.path(), [EdgeId::new(1), EdgeId::new(2)]);

let mut evidence = PointToPointEvidence::default();
workspace.write_evidence(&heuristic, &mut evidence);
assert_eq!(
    instance.check_point_to_point(NodeId::new(2), workspace.distance(), workspace.path(), &evidence),
    Ok(())
);
```

## Python

`campion.path_search.astar` takes a graph, its weights, a source, a target and the heuristic,
one value per node. This is the instance of the Rust example:

```python
from campion import graph, path_search

# The direct arc 0 → 2 is heavier than the way through node 1.
digraph = graph.Digraph(3, [0, 0, 1], [2, 1, 2])

route = path_search.astar(digraph, [10, 1, 1], 0, 2, [2, 1, 0])
print(route.distance, route.edges)
```

```text
2 [1 2]
```

It returns a `Route`, as a contraction hierarchy's query does, whose `distance` is an `int`
and whose `edges` are a read-only `int64` array, or `None` if the source cannot reach the
target. The heuristic must be `int64` too, and an inconsistent one raises `ValueError` with
the message of `AStarError::InconsistentHeuristic`, such as `the heuristic is not consistent
on edge 1 from node 0 to node 1`. Each call makes a fresh workspace.

The weights must be `int64` in the machine's byte order, as in Rust, so a `float64` array
raises `TypeError`, as does any other dtype. A list becomes the array NumPy gives it, an
infinite weight is `graph.INF`, and node ids count from zero. It takes a `Digraph` or a
`Graph`, and releases the GIL while it searches. Everything that Rust refuses raises
`ValueError`, as do a node id outside 32 bits and an array that is not one-dimensional.

## C++

`campion::path_search::AStarWorkspace` answers a query of a graph, its weights, a source, a
target and the heuristic, one `int64_t` value per node. This is the instance of the Rust
example:

```cpp
#include <campion/graph/Digraph.hpp>
#include <campion/path_search/AStarWorkspace.hpp>

namespace graph = campion::graph;
namespace path_search = campion::path_search;

// The direct arc 0 → 2 is heavier than the way through node 1.
const std::array<uint32_t, 3> sources{0, 0, 1};
const std::array<uint32_t, 3> targets{2, 1, 2};
const std::array<int64_t, 3> weights{10, 1, 1};
// A lower bound on each node's distance to node 2.
const std::array<int64_t, 3> heuristic{2, 1, 0};

auto digraph = graph::Digraph::create(3, sources, targets).ok().value();
auto workspace = path_search::AStarWorkspace::create();

auto status = workspace->query(*digraph, weights, 0, 2, heuristic).ok().value();
// status is QueryStatus::Reached, workspace->distance() is 2, and
// workspace->path() holds 1 and 2.
```

The weights must be an `int64_t` span, as in Rust, and an infinite weight is `graph::INF`.
Node ids count from zero. `query` takes the `Digraph` or the `Graph` of `campion/graph` and
returns a `QueryStatus`. After `Reached`, `distance()` is the distance and `path()` the edges
of a shortest path, as `uint32_t` ids from the source to the target. After `Unreachable`,
`distance()` is `graph::INF` and `path()` is empty. The span stays valid until the next
query. The workspace is Rust's `AStarWorkspace`: once it has answered a query, a query with no
more nodes and no more arcs to search allocates nothing, and a refusal keeps the previous
answer. The results match Rust's exactly. C++ has no `write_evidence` and no
`check_point_to_point`, so to check a path, use the Rust ones.

Each refusal is an error result rather than an exception, a `path_search::PathError`:

- `WeightCount`: the weight span does not have one weight per edge.
- `NegativeWeight`: a weight is below zero.
- `Overflow`: weights past the [range](#why-i64-only-and-the-range).
- `UnknownSource`: the source is not below the node count.
- `UnknownTarget`: the target is not below the node count.
- `HeuristicCount`: the heuristic does not have one value per node.
- `HeuristicOutOfRange`: a heuristic value is negative or above 2⁶² − 1.
- `InconsistentHeuristic`: the heuristic is not consistent on some edge, as
  [The heuristic](#the-heuristic) says.
- `Panic`: Campion panicked, which is a bug. A workspace's answer has no meaning until its
  next query.

`Digraph::create` and `Graph::create` refuse their input with the `GraphError` values that
[Kruskal's page](graph-kruskal.md#c) lists. A query runs to completion.

## Measured results

These figures come from `benchmarks/path-search-astar.toml`, which has a 60-second time
limit. They were measured at commit `69cbe109` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is evidence, so it
is not committed.

```sh
just bench benchmarks/path-search-astar.toml > target/path-search-astar.jsonl
```

| Instance | Nodes | Distance | Microseconds |
|---|---:|---:|---:|
| `grid-digraph-4x4-1.dimacs` | 16 | 1,690 | 58.708 |
| `grid-digraph-30x30-1.dimacs` | 900 | 14,041 | 92.666 |
| `grid-digraph-100x100-1.dimacs` | 10,000 | 45,862 | 1,185.708 |

All three runs finished with an optimal outcome and no contradiction, and each matched its
known optimum.

`benchmarks/path-search-astar.toml` holds the three generated grids of the contraction
hierarchy's manifest, 4 × 4, 30 × 30 and 100 × 100 nodes whose arcs run both ways, with
weights from 1 to 1000, and the same optima. Each run queries from the first node to the last
with the zero heuristic. The manifest test checks every result with `check_query` and
compares it with the brute-force oracle where the oracle fits. Where it does not, the test
asserts that the path has more edges than the fewest possible, which a search counting arcs
would miss.

The contraction hierarchy's page reports [road network figures](path-search-contraction-hierarchy.md#road-networks)
that include A* on the DIMACS Rome99 and New York graphs, and
[batches of guided queries and A* with landmarks](path-search-contraction-hierarchy.md#validated-a-and-landmarks).
Guided queries from 100 sources to one target took 0.51 times the median time of queries that
check the heuristic each time on Rome99 with the landmark heuristic. On New York they took 0.68
times with the landmark heuristic and 0.85 times with the coordinate heuristic.

## References

- P. E. Hart, N. J. Nilsson and B. Raphael, A formal basis for the heuristic determination of
  minimum cost paths, IEEE Transactions on Systems Science and Cybernetics 4(2), 1968.
