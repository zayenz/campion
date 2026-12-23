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

`shortcut_count()` gives the hierarchy's shortcuts and `heap_bytes()` the bytes its arrays
reserve on the heap. Python and C++ have `shortcut_count` only.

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

### Road networks

`just road-benchmark` measures routing on two road networks of the 9th DIMACS Implementation
Challenge on shortest paths:
Rome99, 3,353 nodes and 8,870 arcs, and USA-road-d.NY, 264,346 nodes and 733,846 arcs, both
with distances as weights. The recipe fetches the files listed in `benchmarks/road-networks.txt`
into `target/road-networks`, checks each against its pinned sha256, and runs the bench in
`crates/campion-path-search/benches/road_networks`. The challenge's own URLs answered 404 in
December 2026, so the bytes came from the Internet Archive's copies of those URLs. The files
are not committed.

The bench times each contender on 1,000 local pairs and 1,000 long pairs from the same seeded
sources. A local pair's target is among the first 300 nodes that Dijkstra's algorithm from the
source settles. A long pair's target is drawn from all nodes. The contenders are a query through
the hierarchy, bidirectional Dijkstra, A* and Dijkstra's algorithm stopped when it settles the
target. A* runs twice. Once with the coordinate heuristic, on NY only, because Rome99 has no
`.co` file: the straight-line distance between the nodes' coordinates, with longitude scaled by
the cosine of the mean latitude, times the least weight per unit of that distance over all
arcs, rounded down. The A* query accepted it as consistent on every arc. And once with a
heuristic of zero, which is Dijkstra's algorithm plus the arc check, not A*. Each A* query
checks every arc's consistency, about 1 ms on NY, and the coordinate heuristic's table for the
target is filled inside the timed query, about 0.8 ms more. For batches, 100 sources to each of
10 targets, it times one Dijkstra solve on the reversed graph plus a lookup per source against
a query per source.

Before anything is timed, every answer of every contender, and of each reverse solve, is
compared with the library's full Dijkstra solve from its source, and all agreed. Each timed
answer is compared with the checked one after its timer stops. The contenders take turns, and
their order rotates from one pair, or batch, to the next.

The figures come from one run of `just road-benchmark` with the change that added it, on top of
commit `261e875e`, on an Apple M1 Max with 10 logical cores and 64 GiB of memory, running
macOS, with rustc 1.98.1 in the bench profile. They were measured under load: other jobs held
the load average at 293 when the run started and 297 when it ended, on 10 cores. Preemption
inflates the means and maxima most, so the tables and the comparisons use medians. It also
inflates long timed intervals more than short ones: a random query by Dijkstra or bidirectional
Dijkstra took 1.6 to 2.8 times as long inside a timed batch of 100 as when timed alone. Ratios
between intervals of similar length are therefore firmer than the absolute times, while the
break-even counts below, which divide a build of seconds by savings of microseconds to
milliseconds, may be off by a factor of about 2 to 3. A re-run on a quiet machine could refine
both. The raw output is kept outside the repository.

| Build | Rome99 | USA-road-d.NY |
| --- | ---: | ---: |
| Build time, median (range) | 0.86 s (0.68–0.99 s), 5 builds | 54.49 s (46.78–57.64 s), 3 builds |
| Shortcuts | 11,391 | 874,922 |
| Heap bytes, from `heap_bytes()` | 1,399,408 (417 per node) | 94,903,960 (359 per node) |

Median query time in µs, with the range over the 1,000 pairs:

| Contender | Rome99 local | Rome99 long | NY local | NY long |
| --- | ---: | ---: | ---: | ---: |
| Contraction hierarchy | 4.4 (0.5–1,514) | 16.2 (1.1–43,432) | 9.4 (1.5–1,978) | 281.7 (22.3–35,802) |
| Bidirectional Dijkstra | 7.3 (0.2–291) | 110.5 (1.3–45,818) | 9.7 (0.7–3,391) | 17,639 (51–395,866) |
| A*, coordinate heuristic | – | – | 1,794 (1,612–82,807) | 11,562 (1,649–283,703) |
| A*, zero heuristic (Dijkstra baseline) | 25.1 (11.1–2,122) | 171.5 (13.5–105,666) | 1,021 (907–49,460) | 28,788 (993–279,040) |
| Dijkstra stopped at the target | 11.5 (0.1–11,418) | 154.4 (1.9–62,625) | 13.0 (0.4–3,396) | 24,829 (75–312,652) |

On long NY pairs a query through the hierarchy takes a median 88 times less time than Dijkstra
stopped at the target, 63 times less than bidirectional Dijkstra and 41 times less than A*
with coordinates. On Rome99 the factor over Dijkstra is 9.5. On local pairs the hierarchy and
bidirectional Dijkstra take about the same time on NY, 9.4 and 9.7 µs, and A* costs far more
than either, because its arc check and heuristic table cover the whole graph on every query.

The build pays for itself after the number of queries below: the median build time over the
contender's median time per query less the hierarchy's.

| Compared with | Rome99 local | Rome99 long | NY local | NY long |
| --- | ---: | ---: | ---: | ---: |
| Bidirectional Dijkstra | 291,449 | 9,143 | 187,244,494 | 3,139 |
| A*, coordinate heuristic | – | – | 30,526 | 4,830 |
| A*, zero heuristic | 41,632 | 5,549 | 53,886 | 1,911 |
| Dijkstra stopped at the target | 121,715 | 6,236 | 14,859,053 | 2,220 |

So on NY the hierarchy repays its build after about 2,200 long queries against Dijkstra, and
after about 3,100 against bidirectional Dijkstra. On local traffic alone it hardly ever repays
it.

Median time for a batch of 100 sources to one target, over the 10 targets, in µs:

| Method | Rome99 | NY |
| --- | ---: | ---: |
| One reverse Dijkstra solve plus lookups | 303.9 (277–515) | 85,519 (33,503–175,528) |
| Contraction hierarchy per source | 1,112 (822–39,549) | 23,889 (10,504–161,936) |
| Bidirectional Dijkstra per source | 17,666 (8,135–132,004) | 4,878,095 (2,022,457–6,094,578) |
| Dijkstra stopped at the target per source | 41,809 (6,460–181,326) | 6,720,620 (2,066,739–11,829,738) |

The reverse solve costs as much as about 27 queries through the hierarchy on Rome99 and 358 on
NY, so with a hierarchy built, a batch of fewer sources than that is cheaper by queries. The
last two rows time the longest intervals and are inflated the most, so the comparison with them
uses the medians of the long pairs, timed one query at a time. By those, the reverse solve costs
as much as 2.0 queries by Dijkstra stopped at the target on Rome99 and 3.4 on NY, and as much as
2.8 and 4.8 by bidirectional Dijkstra. Without a hierarchy, the reverse solve therefore wins
once a batch has more than about 5 sources on these networks.

## References

- R. Geisberger, P. Sanders, D. Schultes and D. Delling, Contraction hierarchies: faster and
  simpler hierarchical routing in road networks, WEA 2008, LNCS 5038.
- The [`fast_paths`](https://github.com/easbar/fast_paths) crate by A. Ebner, MIT OR
  Apache-2.0, was read for its parameters. No code was copied.
