# Dijkstra's shortest paths

Maturity: preview. The module is `campion_path_search::dijkstra`, reached through the facade
as `campion::path_search::dijkstra`, and its id in run records is `path-search.dijkstra`.
Python reaches it as `campion.path_search.dijkstra`, and C++ as
`campion::path_search::Int64DijkstraWorkspace` and `Float64DijkstraWorkspace`.

## What it does

Dijkstra's algorithm finds the shortest paths from one source to every node of a graph whose
weights are not negative.

The instance, the result, the range rule and the check belong to the single-source shortest
path problem in `campion_path_search::single_source`, which
[Bellman-Ford](path-search-bellman-ford.md) shares. `single_source::Instance::directed`
takes a `Digraph`, a weight per edge of any `Cost` type and a source, and
`Instance::undirected` takes a `Graph`, whose edges can be used both ways.
`dijkstra::shortest_paths` returns `ShortestPaths`, or `dijkstra::NegativeWeight` if a
weight is below zero:

- `distances` holds each node's distance from the source, indexed by node id, and infinity
  for a node the source cannot reach.
- `parents` holds each node's parent edge, the edge by which a shortest path enters it.
  Following parents back from a node traces a shortest path from the source. The source
  and the nodes it cannot reach have none.

On `i64` the distances are exact. On `f64` they are optimal in the arithmetic of `f64`, as
[Exactness](#exactness) explains.

The heap is `campion-graph`'s `FourAryHeap`, with lazy deletion: a node is pushed each time
its distance improves, and a stale copy is skipped when it comes out. That takes
O((n + m) log m) time for n nodes and m edges. The solve runs to completion, so it ignores
`Limits`.

## Weights, self-loops and parallel edges

- **Negative weights.** An instance accepts them, and Dijkstra refuses the first one as
  `dijkstra::NegativeWeight`. On `f64`, −0.0 is not below zero and is accepted.
  Bellman-Ford takes negative weights.
- **Infinite weights.** An infinite weight makes its edge absent, so a node entered only
  by such edges, or reached only through them, is unreachable.
- **Self-loops.** A self-loop can never shorten a path, so the search needs no special
  case for it. Its weight still counts towards the [range](#range).
- **Parallel edges.** Each keeps its own id, and the lightest serves.

A single node gives a distance of zero and no parent.

## Ties and determinism

The distances are a function of the input. Permuting the edges leaves every distance
unchanged, on `f64` too, because a distance is the least sum over a set of paths.

The parents are deterministic too. Nodes settle in order of (distance, node id), each
node's arcs are tried in the graph's order, by head and then arc id, and a node keeps the
first edge that reached its final distance. Among tied paths the edge order therefore
decides which one a parent follows, so permuting the edges can change the parents but not
the distances.

## The workspace

`dijkstra::DijkstraWorkspace` holds the distances, the parents and the heap, and repeats a
solve without allocating. Its `solve` returns the same `NegativeWeight` error and then
leaves the previous result in place. Once it has solved an instance, a solve with no more nodes and no
more arcs to search allocates nothing, whatever the weights. A directed edge gives one arc
to search and an undirected edge two. The heap reserves room for every arc on each solve,
because how many stale copies it holds at its peak depends on the weights. A test with a
counting allocator shows this, including new weights that fill the heap with far more stale
copies than the first solve did.

## Checking a result

`Instance::check_shortest_paths` confirms distances and parents from the input alone. It
walks the edges rather than the search's adjacency, and shares nothing with the search but
the rule that an infinite weight makes its edge absent. It requires, in this order:

1. A distance and a parent per node.
2. Every distance infinite, or finite and at most L in magnitude, the limit that
   [Range](#range) defines.
3. The source at distance zero, with no parent.
4. Feasible potentials: no usable arc from a node at a finite distance leads to a node
   whose distance is above the tail's distance plus the weight. This also proves that the
   source cannot reach the nodes at infinite distance.
5. Tight parents: every other node at a finite distance has a parent edge that enters it
   from a node at a finite distance, and its distance is that node's distance plus the
   weight. A node at infinite distance has no parent.
6. No cycle among the parents.

Steps 3 and 4 give, by induction along any path from the source, that each claimed distance
is at most that path's sum. Steps 5 and 6 make each finite distance the sum of a real path,
the one its parents trace back to the source. So the claimed distances are the shortest. A
negative claimed distance fails step 4 or 5, because with weights that are not negative
every path sum is at least zero. The check accepts negative distances in range because
Bellman-Ford shares it.

Step 6 is needed because zero weights allow a cycle of tight arcs whose distances are all
too low: with arcs 0 → 1 of weight 5 and 1 → 2 and 2 → 1 of weight 0, the claim that nodes 1
and 2 are at distance 3, each the parent of the other, passes every other step. The limit in
step 2 keeps the sums of steps 4 and 5 clear of saturation, because claimed distances are
unbounded input.

`single_source::Instance` also implements `campion_core::SolutionChecker`, with
`ShortestPaths` as the assignment. It runs that check and recomputes the sum of the finite
distances as the cost. A claim is refused with `single_source::Violation`.

## Exactness

On `i64` every result is exact, and the check is a proof.

A solve adds the weights of a path from the source in path order, rounding each time. On
`f64` a returned distance is exactly the least such sum over all paths from the source, so
the result is optimal in the arithmetic it uses, and it can differ from the exact real
distance by rounding. It equals the exact distance when the weights are integers and
(n − 1)W is at most 2⁵³, with W as [Range](#range) defines it. There is no tolerance and no
clamp.

The check computes in the same arithmetic. On `f64` it proves that the distances are the
least path sums in that arithmetic, and it proves them exact when the weights and the
claimed distances are integers and L + W is at most 2⁵³.

The recorded sum of the distances is rounded in node order on `f64`. It is exact when the
distances are integers and their sum is at most 2⁵³, which (n − 1)W at most 2⁵³ does not
ensure.

## Range

`Cost::plus` saturates, so `Instance::directed` and `Instance::undirected` return
`PathError::Overflow` for weights that could reach the end of the range. Let W be the
largest magnitude of a finite weight of any edge, self-loops and edges the source cannot
reach included, or zero if no weight is finite. For the weights Dijkstra takes, that is the
largest weight. [Bellman-Ford's range](path-search-bellman-ford.md#range) explains how the
same rule covers negative weights. Let k be 4n rounded up to a power of two. Then kW must stay
finite: on `i64` below `i64::MAX`, which is its infinity, and on `f64` at most `f64::MAX`.
With three nodes, k is 16, so the largest `i64` weight accepted is 2⁵⁹ − 1 and 2⁵⁹ is
refused. On `f64`, `f64::MAX / 16.0` is accepted and the next value up is refused.

A shortest distance is at most (n − 1)W, and on `f64` rounding keeps it below 2nW for any n
below 2³². A check refuses a finite claimed distance above L = kW / 2, which is at least
2nW, so every true distance passes, and every sum a check computes is at most L + W ≤ kW.
The factor 4 rather than 2 is what keeps the bound on `f64` rigorous.

The sum of the distances, which the run record holds as its cost, can reach about n²W / 2,
which this rule does not bound. `single_source::distance_sum` adds the finite distances in
node order and returns `None` if the sum overflows, which on `i64` includes a sum that
lands exactly on `i64::MAX`. The partial sums never decrease and infinity absorbs, so a
finite result shows that no addition overflowed. With negative distances it adds them
apart, as Bellman-Ford's page says. A chain of sixteen nodes with every weight
2⁵⁷ − 1 passes the entry rule, and its distances add up to 120 times the weight, beyond
`i64`.

Entry also refuses a wrong number of weights, NaN and negative infinity on any edge, and a
source the graph lacks, which includes every source of a graph with no nodes. After that a
solve fails only on a negative weight.

## The oracle

`campion_path_search::brute_force::shortest_distances` enumerates every simple path from
the source over edges of finite weight, depth first, and keeps the least sum per node. It
sums each path from the source in path order, as the search does, so on `f64` the two agree
exactly. It never prunes a path by the best sum found so far, so it shares nothing else with
the search. Above `MAX_PATH_STEPS`, which is 2²⁰ arcs examined, it returns
`TooManyPathSteps`. It also reports a negative cycle, which only negative weights can make.
Its registry entry is `path-search.brute_force`, at experimental level.

Tests compare the two on small digraphs and graphs with many zero weights, ties, parallel
edges, self-loops and infinite edges, on `i64` and on `f64`.

## Command line

```sh
cargo run --release -p campion-cli -- path-search shortest-paths crates/campion-path-search/tests/fixtures/tiny-sp.dimacs
```

```text
status: Feasible
summary: 5
assignment: 0 2 3 inf
```

`campion path-search shortest-paths` reads a DIMACS `p sp` file, which may be compressed as
`.gz`, `.xz` or `.zst`. The file needs an extension, but any extension will do. The
`assignment` line gives each node's distance in file order, and `inf` for a node the source
cannot reach. The `summary` line is the sum of the finite distances, which is a summary,
because the problem has no single objective.

`--source` names the source, numbered from one as in the file, and defaults to the first
node. With `--source 3` the same file gives cost 2 and the distances 0 2 0 inf.
`--algorithm` chooses `dijkstra`, the default, or `bellman-ford`.

`--json` prints the run record instead of the summary, with the source in
`solver.configuration.source` and `"inf"` in the certificate for an unreachable node, and
`--help` lists the exit codes. The status is always feasible, because distances always
exist and their sum is a summary, so the record has no bound. A file that cannot be read, a negative weight, weights out of range, a sum of
distances that overflows and a source beyond the file print an error and exit with code 1,
and `--source 0` exits with code 2. `statistics.nodes` is zero, because it does not count
search nodes. The run record has no place for the parents, which the library returns.

## Rust

The crate is not published yet, so depend on it by path, or on the facade.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_graph::{Digraph, EdgeId, NodeId};
use campion_path_search::dijkstra::shortest_paths;
use campion_path_search::single_source::{Instance, distance_sum};

// The direct arc to node 2 is heavier than the way through node 1.
let graph = Digraph::from_edges(3, &[0, 0, 1], &[2, 1, 2])?;
let weights = [10, 1, 1];
let instance = Instance::directed(&graph, &weights, NodeId::new(0))?;

let paths = shortest_paths(&instance)?;
assert_eq!(paths.distances, [0, 1, 2]);
assert_eq!(paths.parents, [None, Some(EdgeId::new(1)), Some(EdgeId::new(2))]);
assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));

let sum = distance_sum(&paths.distances).unwrap();
assert_eq!(instance.check(&Solution::new(paths, sum).unwrap()), Ok(()));
```

## Python

`campion.path_search.dijkstra` takes a `campion.graph.Digraph` or `Graph` directly, with a
weight per edge and a source. This is the instance of the Rust example:

```python
from campion import graph, path_search

# The direct arc to node 2 is heavier than the way through node 1.
digraph = graph.Digraph(3, [0, 0, 1], [2, 1, 2])

paths = path_search.dijkstra(digraph, [10, 1, 1], 0)
print(paths.distances, paths.parents)

# A Graph runs each edge both ways, so node 2 reaches node 0 too.
print(path_search.dijkstra(graph.Graph(3, [0, 0, 1], [2, 1, 2]), [10, 1, 1], 2).distances)
```

```text
[0 1 2] [-1  1  2]
[2 1 0]
```

The ends may be NumPy arrays of any integer dtype or lists of integers, and a node id counts
from zero, so the source is one less than the command line's `--source`. The dtype of the
weights chooses the cost type, which must be `int64` or `float64` in the machine's byte
order, and nothing is cast implicitly. A list becomes the array NumPy gives it. An infinite
weight is `graph.INF` in an `int64` array and `math.inf` in a `float64` array.

The result is a `ShortestPaths`, whose `distances` are a read-only array of the weights'
dtype, with the infinite weight for a node the source cannot reach, and whose `parents` are
a read-only `int64` array of edge ids, with -1 for none. They match Rust's exactly, and on
`float64` they round as [Exactness](#exactness) says. Python has no workspace and no
checker, so to check a result, use the Rust one.

Everything that Rust refuses raises `ValueError`: the wrong number of weights, a weight that
is NaN, negative infinity or negative, a source the graph lacks, or weights past the
[Range](#range). A node id outside 32 bits, a negative source and an array that is not
one-dimensional do too. Another dtype raises `TypeError`, as does a `graph` of neither kind.
The solve releases the GIL and runs to completion, so Ctrl-C has no effect until it returns.

## C++

`campion/path_search` takes the `Digraph` or `Graph` of `campion/graph` directly. An
`Int64DijkstraWorkspace` or `Float64DijkstraWorkspace` solves from a source, given a weight
per edge, and keeps its result. This is the instance of the Rust example:

```cpp
#include <campion/graph/Digraph.hpp>
#include <campion/path_search/Int64DijkstraWorkspace.hpp>

namespace graph = campion::graph;
namespace path_search = campion::path_search;

// The direct arc to node 2 is heavier than the way through node 1.
const std::array<uint32_t, 3> sources{0, 0, 1};
const std::array<uint32_t, 3> targets{2, 1, 2};
const std::array<int64_t, 3> weights{10, 1, 1};

auto digraph = graph::Digraph::create(3, sources, targets).ok().value();
auto workspace = path_search::Int64DijkstraWorkspace::create();
if (workspace->shortest_paths(*digraph, weights, 0).is_ok()) {
    // workspace->distances() holds 0, 1 and 2, and workspace->parents() -1, 1 and 2.
}
```

`shortest_paths` is overloaded on a `Graph` too, which runs each edge both ways.
A node id counts from zero, as every id in `campion::graph` does, so the source is one less
than the command line's `--source`. An `int64_t` weight span returns `Int64` results, and a
`double` span `Float64` ones, and nothing is converted implicitly. An infinite weight is
`graph::INF` in an `int64_t` span and `std::numeric_limits<double>::infinity()` in a
`double` span. No call keeps a span.

`distances()` holds Rust's distances, with the infinite weight for a node the source cannot
reach, and `parents()` its parents as `int64_t` edge ids, with -1 for none. The spans stay
valid until the next solve. The workspace is Rust's [workspace](#the-workspace): once it has
solved an instance, a solve with no more nodes and no more arcs to search allocates nothing,
whatever the weights, and a refusal keeps the previous result. The results match Rust's
exactly, and on `double` they round as [Exactness](#exactness) says. C++ has no checker, so
to check a result, use the Rust one.

Each refusal is an error result rather than an exception, a `path_search::PathError`:

- `WeightCount`: the weight span does not have one weight per edge.
- `InvalidWeight`: a `double` weight is NaN or negative infinity.
- `UnknownSource`: the source is not below the node count.
- `Overflow`: weights past the [Range](#range).
- `NegativeWeight`: a weight is below zero. On `double`, -0.0 is not.
- `Panic`: Campion panicked, which is a bug. The workspace's results have no meaning until
  its next solve.

`Digraph::create` and `Graph::create` refuse their input with the `GraphError` values that
[Kruskal's page](graph-kruskal.md#c) lists. The solve runs to completion.

## Measured results

These figures come from `benchmarks/path-search-dijkstra.toml`, which has a 60-second time
limit. They were measured at commit `e1adbaf5` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is evidence, so it
is not committed.

```sh
just bench benchmarks/path-search-dijkstra.toml > target/path-search-dijkstra.jsonl
```

| Instance | Nodes | Arcs | Distance sum | Microseconds |
|---|---:|---:|---:|---:|
| `rooted-gnm-10-1.dimacs` | 10 | 29 | 3395 | 2.958 |
| `rooted-gnm-2000-1.dimacs` | 2,000 | 9,999 | 2255727 | 365.041 |
| `rooted-gnm-20000-1.dimacs` | 20,000 | 99,999 | 30376278 | 4,561.917 |

All three runs finished with an optimal outcome and no contradiction. The first entry's
known value comes from the oracle. The other two are too large for it, so their known
values are the solver's own results accepted by its checker. Every known value is a
regression value, because the cost is a summary.

`benchmarks/path-search-dijkstra.toml` holds three generated digraphs from `rooted_gnm`, a
random tree from node 0 with extra random arcs, with weights from 0 to 1000. The manifest
test asserts that each has a shortest path through an extra arc and one of more arcs than
the fewest, so neither a search along the tree nor one by the number of arcs would pass it.

## References

- E. W. Dijkstra, A note on two problems in connexion with graphs, Numerische Mathematik 1,
  1959.
- D. B. Johnson, Priority queues with update and finding minimum spanning trees,
  Information Processing Letters 4, 1975.
- M. Chen, R. A. Chowdhury, V. Ramachandran, D. L. Roche and L. Tong, Priority queues and
  Dijkstra's algorithm, UTCS technical report TR-07-54, 2007.
