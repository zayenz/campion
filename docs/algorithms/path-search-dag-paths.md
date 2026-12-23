# Shortest and longest paths in DAGs

Maturity: preview. The module is `campion_path_search::dag_paths`, reached through the
facade as `campion::path_search::dag_paths`, and its id in run records is
`path-search.dag_paths`. Python reaches it as `campion.path_search.dag_shortest_paths` and
`dag_longest_paths`, and C++ as `campion::path_search::dag_shortest_paths` and
`dag_longest_paths`.

## What it does

In a directed graph with no cycle, `dag_paths::shortest_paths` finds the shortest paths from
one source to every node, and `dag_paths::longest_paths` the longest, both in O(n + m) time
for n nodes and m edges. Weights may be negative. A graph with a cycle has no topological
order, and either solve refuses it with the cycle as the error.

It takes the instance of [Dijkstra's algorithm](path-search-dijkstra.md) and
[Bellman-Ford](path-search-bellman-ford.md), `single_source::Instance`, with its range rule:

- `shortest_paths` returns a `single_source::ShortestPaths`, with `distances`, infinity for a
  node the source cannot reach, and `parents`, as Bellman-Ford's result does.
- `longest_paths` returns a `single_source::LongestPaths`, with `lengths`, the greatest sum
  along a path from the source to each node, and `parents`, each node's parent edge on a
  longest path. A node the source cannot reach has the length `None`, because `Cost` has no
  negative infinity.
- Either returns `Err(single_source::Cycle)` if the edges of finite weight close a cycle,
  whether or not the source reaches it. A `Cycle` holds a `start` node and the `edges` in
  order, the first leaving the start and the last entering it.

An edge of infinite weight is absent, so it closes no cycle. A self-loop of finite weight
is a cycle of one edge: elsewhere in `campion-graph` a self-loop is inert, but here it would
make a path as short or as long as one likes, depending on its sign. An undirected edge of
finite weight is a cycle of two edges, there and back, so `Instance::undirected` is accepted
only when every weight is infinite.

The longest path of a general graph is NP-hard. Only the DAG case is here.

## The algorithm

`campion_graph::scc` gives a topological order of the edges of finite weight, or a cycle
among them, in O(n + m) time. Self-loops are inert there, so the solve looks for one of
finite weight first. It then takes the nodes in topological order and relaxes the arcs out
of each node at a finite distance. Every arc into a node comes from a node before it, so the
node's distance is final when the solve reaches it. Each node keeps as its parent the first
arc in that order that gives its least distance.

`longest_paths` runs `shortest_paths` on the negated weights, which costs a copy of the
weights, and negates the distances back. Negation keeps every magnitude, so the negated
weights pass the range rule whenever the weights do.

The solves run to completion, so a time limit does not stop them and the runner refuses a
node limit. They are free functions with no workspace.

## Ties and determinism

On `i64` the distances and lengths are functions of the input: permuting the edges leaves
them unchanged. The topological order depends only on which edges exist, so the parents
change with the edge order only among parallel edges. The cycle can change among parallel
edges and between self-loops. A repeated call returns the same result.

## Checking a result

`Instance::check_shortest_paths` checks shortest paths, as on Dijkstra's page, and
`Instance` implements `campion_core::SolutionChecker` for them.

`Instance::check_longest_paths` checks longest paths by reduction to the shortest-path check
on the negated weights:

1. It refuses a claimed length that is infinite, NaN or negative infinity, or finite and above
   L in magnitude, as `Violation::DistanceOutOfRange`, before it negates anything. Every
   length it negates is then exact and finite to negate. This is what excludes `i64::MIN`:
   it has no negation in `i64`, and saturating it would give `i64::MAX`, which is infinity
   and would claim the node unreached.
2. It negates every finite weight and keeps every infinite one, which stays absent. The
   negated weights have the instance's W, k and L. `i64::MIN` is never a weight to negate,
   because the range rule refuses it.
3. It turns `None` into infinity and every other length into its negation, and runs the
   shortest-path check on the negated instance. An edge that gives a shorter path there gives
   a longer path here, and is reported as `Violation::LongerArc`.

On `i64` a passed check proves the lengths the longest and that the source reaches no cycle
of positive total weight. Tests refuse a result with one length changed, shortest distances
claimed as longest lengths, a reachable node claimed unreached, and `i64::MIN` as a length.

`Instance::check_cycle` confirms a `Cycle` from the input alone: at least one edge and at most
n, a start that is a node, and edges of finite weight that each leave the node where the one
before ends, the last returning to the start. It uses no arithmetic, so it is a proof on
either cost type. A claim is refused with `single_source::CycleViolation`.

## Exactness

On `i64` every sum is exact, so every result is exact and both checks are proofs.

On `f64` each distance is the least of its parent candidates, each an earlier node's
distance plus a weight, rounded once. Rounding is monotone, so that is the least path sum in
path order in the arithmetic of `f64`, which is what the shortest-path check asks for. The
check's other conditions hold by construction, and parents always point to an earlier node,
so a returned result always passes its check, and the solve does not run it. Negation is
exact and rounding to nearest symmetric, so the same holds of longest paths. A result can
still differ from the exact real distances by rounding. With integer weights and kW at most
2⁵³, every path sum and every check is exact, and everything said for `i64` holds of the
distances, lengths and parents. The sum of the distances, which the run record holds as its
cost, is exact only under its own condition, given in [Range](#range).

## Range

`Instance::directed` returns `PathError::Overflow` for weights that could reach the end of the
range, by the rule on [Bellman-Ford's page](path-search-bellman-ford.md#range): with W the
largest magnitude of a finite weight and k = 4n rounded up to a power of two, kW must stay
finite, and L = kW / 2. A path in a graph with no cycle is simple, so a shortest or longest
distance is a sum of at most n − 1 weights. Its magnitude is below nW in exact arithmetic,
and below 2nW ≤ L once rounded on `f64`, so each relaxation stays within L + W ≤ kW. With three nodes the largest `i64` magnitude accepted is 2⁵⁹ − 1, for
a weight of either sign.

The sum of the distances or lengths, which the run record holds as its cost, can reach about
n²W / 2. It is computed by `single_source::distance_sum`, and an overflow is an error. On
`f64` it is exact when the distances are integers whose magnitudes sum to at most 2⁵³, which
kW ≤ 2⁵³ does not ensure.

## Tests

Tests generate DAGs with `random_dag`, whose edges all run from a lower id to a higher one,
then relabel the nodes with a random permutation and shuffle the edges, so id order is rarely
topological. With weights from −3 to 3 and some infinite, they compare both solves with the
oracle, `brute_force::shortest_distances`, on DAGs of up to seven nodes, longest paths through
the oracle on negated weights, and with Bellman-Ford on DAGs of up to forty nodes, longest
paths with Bellman-Ford on negated weights. A property test shows that permuting the edges
leaves the distances and lengths unchanged, and another that any digraph is refused exactly
when it has a cycle, with a cycle confirmed from the input. A solve that took the nodes in id
order fails these tests, as a mutation run confirmed.

## Command line

```sh
cargo run --release -p campion-cli -- path-search dag-paths --longest crates/campion-path-search/tests/fixtures/dag-sp.dimacs
```

```text
status: Feasible
summary: 12
assignment: 0 5 1 6 inf
```

`campion path-search dag-paths` reads a DIMACS `p sp` file, which may be compressed as `.gz`,
`.xz` or `.zst`, with the `--source` and `--json` options of `shortest-paths`. It finds
shortest paths, and longest paths with `--longest`. The record's solver configuration holds
the mode, `shortest` or `longest`. In either mode the assignment marks a node the source
cannot reach with `inf`, and no longest length is infinite, so the mark is unambiguous. The
cost is the sum of the other entries. A graph with a cycle, such as
`crates/campion-path-search/tests/fixtures/tiny-sp.dimacs`, prints `status: Infeasible` and
exits with code 3, because the run record has no place for the cycle, which the library
returns. Weights out of range, a sum that overflows and a source beyond the file print an
error and exit with code 1.

## Rust

The crate is not published yet, so depend on it by path, or on the facade.

```rust
use campion_graph::{Digraph, NodeId};
use campion_path_search::dag_paths::longest_paths;
use campion_path_search::single_source::Instance;

// Node 0 reaches node 2 directly, or through node 1. Node 3 reaches nothing.
let graph = Digraph::from_edges(4, &[1, 0, 0], &[2, 1, 2])?;
let weights = [-4, 3, 1];
let instance = Instance::directed(&graph, &weights, NodeId::new(0))?;

match longest_paths(&instance) {
    Ok(paths) => {
        assert_eq!(paths.lengths, [Some(0), Some(3), Some(1), None]);
        assert_eq!(instance.check_longest_paths(&paths.lengths, &paths.parents), Ok(()));
    }
    Err(cycle) => assert_eq!(instance.check_cycle(&cycle), Ok(())),
}
```

## Python

`campion.path_search.dag_shortest_paths` and `dag_longest_paths` take a
`campion.graph.Digraph` or `Graph` directly, with a weight per edge and a source. This is
the instance of the Rust example, with `float64` weights, and then a cycle of two arcs:

```python
from campion import graph, path_search

# Node 0 reaches node 2 directly, or through node 1. Node 3 reaches nothing.
digraph = graph.Digraph(4, [1, 0, 0], [2, 1, 2])

longest = path_search.dag_longest_paths(digraph, [-4.0, 3.0, 1.0], 0)
print(longest.lengths, longest.parents)
print(path_search.dag_shortest_paths(digraph, [-4.0, 3.0, 1.0], 0).distances)

cycle = path_search.dag_shortest_paths(graph.Digraph(2, [0, 1], [1, 0]), [1, 1], 0)
print(cycle.start, cycle.edges)
```

```text
[  0.   3.   1. -inf] [-1  1  2 -1]
[ 0.  3. -1. inf]
0 [0 1]
```

The ends may be NumPy arrays of any integer dtype or lists of integers, and a node id counts
from zero, so the source is one less than the command line's `--source`. The dtype of the
weights chooses the cost type, which must be `int64` or `float64` in the machine's byte
order, and nothing is cast implicitly. A list becomes the array NumPy gives it. An infinite
weight is `graph.INF` in an `int64` array and `math.inf` in a `float64` array.

A shortest-path result is a `ShortestPaths`, as on [Dijkstra's
page](path-search-dijkstra.md#python). A longest-path result is a `LongestPaths`, whose
`lengths` are a read-only array of the weights' dtype and whose `parents` are `int64` edge
ids, with -1 for none. Rust's `None` for a node the source cannot reach becomes negative
infinity: `-graph.INF` on `int64` and `-math.inf` on `float64`, below every length the range
allows. If the graph has a cycle of finite edges, the result is a `Cycle`, whose `start` is
an `int` and whose `edges` are a read-only `int64` array in cycle order. A `Graph` with any
edge of finite weight has one, there and back. The results match Rust's exactly. Python has
no checker, so to check a result, use the Rust one.

Everything that Rust refuses raises `ValueError`: the wrong number of weights, a weight that
is NaN or negative infinity, a source the graph lacks, or weights past the [Range](#range).
A node id outside 32 bits, a negative source and an array that is not one-dimensional do
too. Another dtype raises `TypeError`, as does a `graph` of neither kind. The solve releases
the GIL and runs to completion.

## C++

`campion::path_search::dag_shortest_paths` and `dag_longest_paths` take the `Digraph` or
`Graph` of `campion/graph` directly, with a weight per edge and a source. This is the
instance of the Rust example, with `double` weights:

```cpp
#include <campion/graph/Digraph.hpp>
#include <campion/path_search/Float64LongestPathsOutcome.hpp>
#include <campion/path_search/free_functions.hpp>

namespace graph = campion::graph;
namespace path_search = campion::path_search;

// Node 0 reaches node 2 directly, or through node 1. Node 3 reaches nothing.
const std::array<uint32_t, 3> sources{1, 0, 0};
const std::array<uint32_t, 3> targets{2, 1, 2};
const std::array<double, 3> weights{-4.0, 3.0, 1.0};

auto digraph = graph::Digraph::create(4, sources, targets).ok().value();
auto longest = path_search::dag_longest_paths(*digraph, weights, 0).ok().value();
// longest->status() is PathStatus::Optimal, longest->lengths() holds 0, 3, 1 and
// negative infinity, and longest->parents() -1, 1, 2 and -1.
```

A node id counts from zero, as every id in `campion::graph` does, so the source is one less
than the command line's `--source`. An `int64_t` weight span returns `Int64` results, and a
`double` span `Float64` ones, and nothing is converted implicitly. An infinite weight is
`graph::INF` in an `int64_t` span and `std::numeric_limits<double>::infinity()` in a
`double` span. No call keeps a span.

`dag_shortest_paths` returns a shortest-paths outcome, as on [Bellman-Ford's
page](path-search-bellman-ford.md#c), and `dag_longest_paths` a longest-paths outcome, whose
`lengths()` hold Rust's lengths and whose `parents()` are `int64_t` edge ids, with -1 for
none. Rust's `None` for a node the source cannot reach becomes negative infinity:
`-graph::INF` in `int64_t` and `-std::numeric_limits<double>::infinity()` in `double`, below
every length the range allows. Either `status()` is a `PathStatus`. If the graph has a cycle
of finite edges, it is `Cycle`, and only `cycle_start()` and `cycle_edges()` have meaning:
Rust's cycle, as `uint32_t` ids in cycle order. A `Graph` with any edge of finite weight has
one, there and back. The spans stay valid while the outcome lives. The results match Rust's
exactly. These solves have no workspace in Rust, so C++ has none either, and no checker, so
to check a result, use the Rust one.

Each refusal is an error result rather than an exception, a `path_search::PathError`:
`WeightCount`, `InvalidWeight`, `UnknownSource` and `Overflow` as on [Dijkstra's
page](path-search-dijkstra.md#c), with negative weights allowed, and `Panic` for a bug. The
solve runs to completion.

## Measured results

These figures come from `benchmarks/path-search-dag-paths.toml`, which has a 60-second time
limit. They were measured at commit `e1adbaf5` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is evidence, so it
is not committed.

```sh
just bench benchmarks/path-search-dag-paths.toml > target/path-search-dag-paths.jsonl
```

| Instance | Nodes | Arcs | Distance sum | Microseconds |
|---|---:|---:|---:|---:|
| `rooted-dag-10-2.dimacs` | 10 | 21 | -9012 | 32.083 |
| `rooted-dag-2000-2.dimacs` | 2,000 | 9,999 | -9880291 | 321.500 |
| `rooted-dag-20000-2.dimacs` | 20,000 | 99,999 | -114458575 | 3,376.666 |

All three runs finished with an optimal outcome and no contradiction. The first entry's
known value comes from the oracle. The other two are too large for it, so their known
values are the solver's own results accepted by its checker. Every known value is a
regression value, because the cost is a summary.

`benchmarks/path-search-dag-paths.toml` holds three generated DAGs of 10, 2,000 and 20,000
nodes: a random tree from node 0 and a random DAG of extra edges, with weights from −1000 to
1000. Every node but node 0 is relabelled and the edges are shuffled, so id order is not a
topological order. The manifest measures shortest paths, the default mode. Its test compares
every instance with Bellman-Ford, the smallest with the oracle, checks longest paths too, and
asserts that a solve taking the nodes in id order gives other distances.

## References

- T. H. Cormen, C. E. Leiserson, R. L. Rivest and C. Stein, Introduction to Algorithms,
  section 24.2, Single-source shortest paths in directed acyclic graphs.
