# Contraction hierarchies

Maturity: preview. The module is `campion_path_search::contraction_hierarchy`, reached
through the facade as `campion::path_search::contraction_hierarchy`, and its id in run
records is `path-search.contraction_hierarchy`. Python reaches it as
`campion.path_search.ContractionHierarchy`, and C++ as
`campion::path_search::ContractionHierarchy` and `QueryWorkspace`.

## What it does

A contraction hierarchy answers many shortest-path queries between two nodes of one directed
graph faster than a search per query. `ContractionHierarchy::build` preprocesses a `Digraph`
and its `i64` weights, which must not be negative, once. A `QueryWorkspace` then answers each
query with the distance, or `None` if the target is unreachable, and a shortest path of
original edge ids. `check_query` cross-checks an answer against a checked Dijkstra solve. On
request, `QueryWorkspace::search_evidence` searches the original graph for a potential or an
unreachable set, which `Instance::check_point_to_point` confirms without a search.

The hierarchy is static: it owns its data, and new weights need a new build. An infinite
weight makes its edge absent. The build drops self-loops, and of parallel edges it keeps the
lightest, the lower edge id on ties. It refuses a negative weight, and a query refuses a node
the graph lacks with `UnknownNode`.

## Preprocessing

The build follows Geisberger, Sanders, Schultes and Delling. It contracts the nodes one at a
time on a private overlay of the graph, because a `Digraph` is immutable. Contracting a node x
removes it from the overlay. For each pair of an arc u → x and an arc x → v it then adds a
shortcut u → v of their summed weight, unless a witness search finds a path from u to v that
avoids x and is no longer. Where an arc u → v already exists, the shortcut replaces it only if
it is strictly lighter. A node's rank is its place in the order.

- **Order.** The node of least priority comes first, ties to the lower node id. A node's
  priority is its edge difference, the shortcuts its contraction would add less its arcs on
  the overlay, plus the number of its neighbours already contracted, which spreads the
  contractions over the graph. Priorities are integers. Contracting a node prices its
  neighbours again. Other priorities can grow stale, so a node taken from the heap is priced
  again and contracted only if it still has the least priority; otherwise it goes back with
  its new one.
- **Witness search.** Dijkstra's algorithm on the overlay from u, which never enters x. It
  gives up on paths longer than the heaviest shortcut it could replace, after settling 500
  nodes, or once every candidate head has settled. A search that gives up adds a shortcut that
  may not be needed, which costs query time but never correctness.

Each arc of the result, original or shortcut, is stored at its end of lower rank: in the
upward list of its tail if the head ranks higher, otherwise in the downward list of its head.

## Query and unpacking

A query searches upward from the source and backward from the target through the downward
lists, one step of each in turn. A shortest path has a node of highest rank, which both
searches reach. A side stops once its least distance is no smaller than the best sum found so
far. The other side goes on, and once both have stopped the best sum is the distance.

Unpacking replaces each shortcut by the two arcs it came from, with an explicit stack, which
gives a walk of original edges of the distance's weight. With zero weights that walk can
repeat a node, so a repeated node erases the loop since its first visit, which weighs zero
because the walk is a shortest one. The path is then simple.

Once a `QueryWorkspace` has answered a query on a hierarchy, a query on that hierarchy or a
smaller one allocates nothing.

## Ties and determinism

The build uses no hashing, its witness limit is a fixed constant, its heaps break ties by node
id, and every list keeps insertion order, which follows edge ids and the order of contraction.
So equal graphs and weights give equal hierarchies. A query is deterministic too: the sides
alternate in a fixed order, and the meeting node changes only for a strictly better sum. Among
tied shortest paths the one returned can differ from Dijkstra's, but the distance is the same.

## Why `i64` only

A shortcut stores the sum of two weights, and a query adds the distances of its two searches,
so the hierarchy groups the additions of a path differently from Dijkstra, which adds in path
order. On `i64` every sum is exact. On `f64` rounding could make a distance differ from
Dijkstra's, and from its own path's sum in path order, so an answer could fail its own check.
Callers with integer-valued `f64` weights can convert them.

## Range

The build applies the rule of [Dijkstra's page](path-search-dijkstra.md): with W the largest
finite weight and k 4n rounded up to a power of two, kW must be below `i64::MAX`, or the build
returns `PathError::Overflow`. With L = kW / 2, no shortest distance exceeds L, so the build
drops any candidate shortcut above L, and searches drop any tentative distance above it. Every
arc then weighs at most L and every sum at most kW. The module documentation gives the full
argument.

## Checking and evidence

`check_query` is a Dijkstra cross-check, not a certificate. It runs Dijkstra's algorithm from
the source, checks that result, and compares the claimed distance. It then confirms that the
path is a simple path of finite-weight edges from the source to the target whose weights,
added in path order, give the distance. On `i64` a passed check proves the answer, but each
check takes the time of a full Dijkstra solve.

The labels of a hierarchy query cannot serve as a potential. The forward search finds
distances in the upward graph and the backward search distances in the downward graph.
Neither relaxes an original arc into a node of lower rank, nor an arc between nodes that
neither side settled, and shortcuts are not original arcs. So the labels can break
p(v) − p(u) ≤ w on an original arc u → v, which a potential must meet on every arc.

`QueryWorkspace::search_evidence` builds evidence from a search of its own. It runs
Dijkstra's algorithm on the original graph from the source and stops when the target
settles, as A* with a heuristic of zero. With l(v) a node's label when the search stops and D
the distance, it writes the potential min(l(v), D); for an unreachable target it writes the
set of nodes the search reached. [A*'s page](path-search-astar.md#checking) and the `astar`
module documentation prove that both pass `Instance::check_point_to_point`. The search reads
only the instance, never the hierarchy or its answer, so a wrong answer fails the check.

The search costs up to a full Dijkstra solve, O((n + m) log m), far more than a query through
the hierarchy, so a query never runs it; a caller runs it when it needs evidence. The check
that follows takes O(n + m) time and runs no search. Once the workspace has searched a graph
with at least as many nodes and arcs, and the evidence has held the same kind for as many
nodes, the search and the write allocate nothing.

```rust
use campion_graph::{Digraph, NodeId};
use campion_path_search::contraction_hierarchy::{ContractionHierarchy, QueryWorkspace};
use campion_path_search::single_source::{Instance, PointToPointEvidence};

let graph = Digraph::from_edges(4, &[0, 1, 2, 0], &[1, 2, 3, 3])?;
let weights = [1, 1, 1, 5];
let hierarchy = ContractionHierarchy::build(&graph, &weights)?;
let mut workspace = QueryWorkspace::new();
workspace.query(&hierarchy, NodeId::new(0), NodeId::new(3))?;

let instance = Instance::directed(&graph, &weights, NodeId::new(0))?;
let mut evidence = PointToPointEvidence::default();
workspace.search_evidence(&instance, &mut evidence)?;
assert_eq!(
    instance.check_point_to_point(NodeId::new(3), workspace.distance(), workspace.path(), &evidence),
    Ok(())
);
```

## Testing

Tests compare every query distance with Dijkstra's on generated grids whose arcs run both
ways and on random digraphs, every pair on small graphs and sampled pairs on larger ones, and
pass each answer through `check_query` and through `Instance::check_point_to_point` with the
evidence of `search_evidence`. A property test covers small digraphs with zero, parallel and
infinite edges and self-loops. Other tests build twice and compare, check that a warm
workspace queries and searches for evidence without allocating, feed `check_query` plausible
wrong answers, and confirm that `check_point_to_point` refuses a tampered potential and a
wrong distance with true evidence.

## Command line

```sh
cargo run --release -p campion-cli -- path-search hierarchy crates/campion-path-search/tests/fixtures/tiny-sp.dimacs --target 3
```

```text
status: Optimal
cost: 3
assignment: 0 3
```

`campion path-search hierarchy` reads a DIMACS `p sp` file, builds the hierarchy and answers
one query. `--source` defaults to the first node and `--target` to the last, both counted from
one. The cost is the distance and the assignment lists the path's edge ids, counted from zero
in file order. An unreachable target is `Infeasible`, as is the default target here, node 4,
which nothing reaches. The elapsed time in the record includes the build, so a single query
from the command line is slower than plain Dijkstra; the hierarchy pays off over many
queries.

## Rust

```rust
use campion_graph::{Digraph, EdgeId, NodeId};
use campion_path_search::contraction_hierarchy::{ContractionHierarchy, QueryWorkspace, check_query};
use campion_path_search::single_source::Instance;

// A path 0 → 1 → 2 → 3 with a heavier arc from 0 straight to 3.
let graph = Digraph::from_edges(4, &[0, 1, 2, 0], &[1, 2, 3, 3])?;
let weights = [1, 1, 1, 5];
let hierarchy = ContractionHierarchy::build(&graph, &weights)?;

let mut workspace = QueryWorkspace::new();
workspace.query(&hierarchy, NodeId::new(0), NodeId::new(3))?;
assert_eq!(workspace.distance(), Some(3));
assert_eq!(workspace.path(), [EdgeId::new(0), EdgeId::new(1), EdgeId::new(2)]);

let instance = Instance::directed(&graph, &weights, NodeId::new(0))?;
assert_eq!(check_query(&instance, NodeId::new(3), workspace.distance(), workspace.path()), Ok(()));
```

## Python

`campion.path_search.ContractionHierarchy` builds a hierarchy from a `campion.graph.Digraph`
and its weights, and `query` answers a source and a target. This is the instance of the Rust
example:

```python
from campion import graph, path_search

# A path 0 → 1 → 2 → 3 with a heavier arc from 0 straight to 3.
digraph = graph.Digraph(4, [0, 1, 2, 0], [1, 2, 3, 3])
hierarchy = path_search.ContractionHierarchy(digraph, [1, 1, 1, 5])

route = hierarchy.query(0, 3)
print(route.distance, route.edges)
print(hierarchy.query(3, 0))
```

```text
3 [0 1 2]
None
```

The weights must be `int64` in the machine's byte order, as in Rust, so a `float64` array
raises `TypeError`, as does any other dtype and a `Graph`. A list becomes the array NumPy
gives it, and an infinite weight is `graph.INF`. Node ids count from zero.

`query` returns a `Route`, whose `distance` is an `int` and whose `edges` are a read-only
`int64` array, or `None` if the source cannot reach the target. `node_count` and
`shortcut_count` are as in Rust. The hierarchy keeps one query workspace, so queries reuse
its buffers, and a query from another thread waits for the one in progress. The results
match Rust's exactly. Python has neither `check_query` nor `search_evidence`, so to check a
route, use Rust.

Everything that Rust refuses raises `ValueError`: the wrong number of weights, a negative
weight, weights past the [Range](#range), a hierarchy of too many arcs, or a query node the
graph lacks. A node id outside 32 bits and an array that is not one-dimensional do too. The
build and each query release the GIL and run to completion.

## C++

`campion::path_search::ContractionHierarchy::create` builds a hierarchy from the `Digraph`
of `campion/graph` and its weights, and a `QueryWorkspace` answers a source and a target in
it. This is the instance of the Rust example:

```cpp
#include <campion/graph/Digraph.hpp>
#include <campion/path_search/ContractionHierarchy.hpp>
#include <campion/path_search/QueryWorkspace.hpp>

namespace graph = campion::graph;
namespace path_search = campion::path_search;

// A path 0 → 1 → 2 → 3 with a heavier arc from 0 straight to 3.
const std::array<uint32_t, 4> sources{0, 1, 2, 0};
const std::array<uint32_t, 4> targets{1, 2, 3, 3};
const std::array<int64_t, 4> weights{1, 1, 1, 5};

auto digraph = graph::Digraph::create(4, sources, targets).ok().value();
auto hierarchy = path_search::ContractionHierarchy::create(*digraph, weights).ok().value();
auto workspace = path_search::QueryWorkspace::create();

auto status = workspace->query(*hierarchy, 0, 3).ok().value();
// status is QueryStatus::Reached, workspace->distance() is 3, and
// workspace->path() holds 0, 1 and 2.
status = workspace->query(*hierarchy, 3, 0).ok().value();
// status is QueryStatus::Unreachable, workspace->distance() is graph::INF, and
// workspace->path() is empty.
```

The weights must be an `int64_t` span, as in Rust, and an infinite weight is `graph::INF`.
Node ids count from zero. The hierarchy is built once and never changes, and `node_count()`
and `shortcut_count()` are as in Rust.

`query` returns a `QueryStatus`. After `Reached`, `distance()` is the distance and `path()`
the edges of a shortest path, as `uint32_t` ids from the source to the target. After
`Unreachable`, `distance()` is `graph::INF` and `path()` is empty. The span stays valid until
the next query. The workspace is Rust's `QueryWorkspace`: once it has answered a query on a
hierarchy, a query on that hierarchy, or on one with no more nodes and no more arcs,
allocates nothing, and a refusal keeps the previous answer. A query only reads the
hierarchy, so several workspaces may query one hierarchy at once, from several threads. The
results match Rust's exactly. C++ has neither `check_query` nor `search_evidence`, so to
check a path, use Rust.

Each refusal is an error result rather than an exception, a `path_search::PathError`:

- `WeightCount`: the weight span does not have one weight per edge.
- `NegativeWeight`: a weight is below zero.
- `Overflow`: weights past the [Range](#range).
- `TooManyArcs`: the hierarchy would need more arcs than a `uint32_t` counts.
- `UnknownNode`: a query's source or target is not below the node count.
- `Panic`: Campion panicked, which is a bug. A workspace's answer has no meaning until its
  next query.

`Digraph::create` refuses its input with the `GraphError` values that
[Kruskal's page](graph-kruskal.md#c) lists. The build and each query run to completion.

## Measured results

These figures come from `benchmarks/path-search-contraction-hierarchy.toml`, which has a
60-second time limit. They were measured at commit `e1adbaf5` on an Apple M1 Max with 10
logical cores and 64 GiB of memory, running macOS. The time includes the build of the
hierarchy and is from one run of each instance. To reproduce them, run this from a clean
checkout. The output is evidence, so it is not committed.

```sh
just bench benchmarks/path-search-contraction-hierarchy.toml > target/path-search-contraction-hierarchy.jsonl
```

| Instance | Nodes | Arcs | Distance | Microseconds |
|---|---:|---:|---:|---:|
| `grid-digraph-4x4-1.dimacs` | 16 | 48 | 1690 | 76.834 |
| `grid-digraph-30x30-1.dimacs` | 900 | 3,480 | 14041 | 69,377.791 |
| `grid-digraph-100x100-1.dimacs` | 10,000 | 39,600 | 45862 | 2,152,981.750 |

All three runs finished with an optimal outcome and no contradiction. The first entry's
optimum comes from the oracle. The other two are too large for it, so their optima are the
solver's own results, accepted by its checker.

`benchmarks/path-search-contraction-hierarchy.toml` holds three generated grids of 4 × 4,
30 × 30 and 100 × 100 nodes whose arcs run both ways, with weights from 1 to 1000. Each run
queries from the first node to the last, and its elapsed time includes the build. The manifest
test checks every result with `check_query` and compares it with the brute-force oracle where
the oracle fits. Where it does not, the test asserts that the path has more edges than the
fewest possible, which a search counting arcs would miss. It also asserts that the two smaller
hierarchies have shortcuts.

The divan microbenchmark in `crates/campion-path-search/benches/contraction_hierarchy.rs`
times the same 1,000 seeded pairs on a 317 × 317 grid, 100,489 nodes with arcs both ways and
weights from 1 to 1000, through the hierarchy and through Dijkstra's algorithm stopped when it
settles the target. It first confirms that the two agree on every pair.

```sh
cargo bench -p campion-path-search
```

| Measurement | Samples | Median | Mean |
| --- | --- | --- | --- |
| Query through the hierarchy | 1,000 | 246.2 µs | 228.3 µs |
| Query by Dijkstra stopped at the target | 1,000 | 7.874 ms | 7.906 ms |
| Build of the hierarchy | 5 | 38.56 s | 38.58 s |

Each query sample is one pair, so every pair is timed once. A query through the hierarchy is
about 32 times faster than Dijkstra's algorithm stopped at the target, so the build pays for
itself after roughly 5,100 queries. These figures come from one run of
`cargo bench -p campion-path-search` at commit `e1adbaf5` on the same machine, with rustc
1.98.1, in the bench profile.

## References

- R. Geisberger, P. Sanders, D. Schultes and D. Delling, Contraction hierarchies: faster and
  simpler hierarchical routing in road networks, WEA 2008, LNCS 5038.
- The [`fast_paths`](https://github.com/easbar/fast_paths) crate by A. Ebner, MIT OR
  Apache-2.0, was read for its parameters. No code was copied.
