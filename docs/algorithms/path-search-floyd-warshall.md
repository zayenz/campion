# Floyd-Warshall all-pairs shortest paths

Maturity: preview. The module is `campion_path_search::floyd_warshall`, reached through the
facade as `campion::path_search::floyd_warshall`, and its id in run records is
`path-search.floyd_warshall`. Python reaches it as `campion.path_search.floyd_warshall`, and
C++ as `campion::path_search::floyd_warshall`.

## What it does

The Floyd-Warshall algorithm finds the shortest paths between every pair of nodes of a graph
whose weights may be negative. If the graph has a cycle of negative total weight anywhere,
the nodes on it have no shortest path to themselves, and it returns that cycle instead. It
suits dense graphs. [Johnson's algorithm](path-search-johnson.md) solves the same problem,
with the same instance and result, and suits sparse ones.

`campion_path_search::all_pairs` holds what the two share. `all_pairs::Instance::directed`
takes a `Digraph` and a weight per edge of any `Cost` type, and `Instance::undirected` takes a
`Graph`, whose edges can be used both ways. An infinite weight makes its edge absent.
`floyd_warshall::shortest_paths` returns an `all_pairs::ShortestPathsOutcome`, or an
`all_pairs::AllPairsError`:

- `Optimal(ShortestPaths)` holds two row-major n × n matrices. `distances` has the distance
  from s to t at `s * n + t`, infinity where s cannot reach t, and zero from a node to
  itself. `parents` has, at the same place, the edge by which a shortest path from s enters
  t. So row s is the single-source result from s, as
  [Bellman-Ford](path-search-bellman-ford.md) gives it.
- `Infeasible { cycle }` holds a `single_source::NegativeCycle`: a `start` node and the
  `edges` of the cycle in order, the first leaving the start and the last entering it.
- `AllPairsError::TooLarge` reports that an n × n matrix does not fit in memory, which the
  solve checks before anything else. `AllPairsError::Rounding` reports that rounding on
  `f64` broke the result, as [Exactness](#exactness) explains.

`all_pairs::Instance::path(&paths, s, t)` follows the parents back from t and returns the
edges of a shortest path from s to t in path order, or `None` if s cannot reach t. Its
weights, added from zero in path order, give the reported distance.

The matrices start with zero on the diagonal and the lightest edge between each pair, the
first in id order among equals. A self-loop lighter than zero sets the diagonal. Phase k
lets paths pass through node k: each pair (i, j) for which d(i, k) + d(k, j) is lower takes
that distance and the parent of (k, j). That takes O(n³ + m) time for n nodes and m edges,
and two n² matrices. The solve runs to completion, so a time limit does not stop it and the
runner refuses a node limit.

## Negative cycles

After phase k, d(i, j) is at most the sum along any path from i to j whose inner nodes are
at most k. A negative cycle among those nodes gives one of its nodes a negative diagonal
entry, so the solve checks the diagonal after setting up and after each phase, and stops at
the first negative entry. Stopping there keeps the arithmetic in range. Without it,
distances on a negative cycle can fall exponentially from phase to phase, as Hougardy
shows. The solve also stops if a distance falls below −L, with L from [Range](#range),
which on `i64` implies a negative diagonal after the same phase. So at the start of a phase
every finite distance lies between −L and L. It is not above L, because it is at most a sum
of the weights along some simple path, added in some order, which includes an entry that
was infinite and became finite. That sum has at most n − 1 weights, so it is at most
(n − 1)W, and below 2nW ≤ L once rounded on `f64`. A phase adds two such distances, so
every sum lies within 2L = kW of zero.

Once a cycle is negative, the parents can stop tracing the distances, so they are no
witness. With a negative entry at (c, c), the solve runs Bellman-Ford from c instead. On
`i64` that entry is the sum of a closed walk from c, which holds a negative cycle that c
reaches, so Bellman-Ford finds one and its check passes. That takes O(nm) time, once.

A negative cycle anywhere is an outcome, whichever nodes it passes and whether or not the
first node reaches it. An undirected edge of negative weight is a negative cycle, there and
back, and a self-loop of negative weight is a cycle of one edge.

## Ties and determinism

On `i64` the distances, and whether there is a negative cycle, are a function of the input:
permuting the edges leaves them unchanged. The parents and the cycle found depend on the edge
order, and among tied paths they can differ from Johnson's. A repeated call returns the same
result.

## Checking a result

`all_pairs::Instance::check_shortest_paths` requires n² distances and n² parents, and then
runs the single-source check of [Dijkstra's page](path-search-dijkstra.md) on every row, with
that row's node as the source. Each row is confirmed from the input alone, so on `i64` a
passed check proves every distance the shortest and, since every node is a source, that the
graph has no negative cycle. A claim is refused with `all_pairs::MatrixViolation`, which
names the row and the single-source violation.

`all_pairs::Instance::check_negative_cycle` runs the single-source cycle check of
[Bellman-Ford's page](path-search-bellman-ford.md) with the cycle's start as the source,
which always reaches it.

`all_pairs::Instance` implements `campion_core::SolutionChecker` with `ShortestPaths` as the
assignment. Its cost is the sum of the finite distances over the whole matrix: each node adds
zero for itself, and a pair whose target its source cannot reach has an infinite distance,
which the sum leaves out, as a single-source sum leaves out a node the source cannot reach.

## Exactness

On `i64` every sum is exact, so every result is exact, both checks are proofs, and the solve
never returns `Rounding`.

A distance of Floyd-Warshall is a sum of two distances rather than a sum in path order. So
before it returns, the solve sets every distance to the sum along its parents from the
source in path order, and runs the check on every row, in O(n(n + m)) time. On `i64` the
sums are the same and the check passes. On `f64` a returned distance is then the least sum in
path order over all paths, in the arithmetic of `f64`, as on Bellman-Ford's page, and rounding
can hide a negative cycle. If the check fails, or a negative diagonal is not confirmed by
Bellman-Ford, the solve returns `Rounding`. With arcs (0, 1, 0.1), (1, 2, 0.4) and
(2, 1, −0.4), phase 2 lowers d(0, 1) from 0.1 to 0.09999999999999998 around a cycle of weight
zero, and the parents of nodes 1 and 2 in row 0 point at each other, so the solve returns
`Rounding`.

With integer weights and k²W at most 2⁵³, with k and W from [Range](#range), every sum is
exact, so everything said for `i64` holds. That excludes the sum of the distances, which is
exact when the sum of their magnitudes is at most 2⁵³.

## Range

`Cost::plus` saturates, so `Instance::directed` and `Instance::undirected` return
`PathError::Overflow` for weights that could reach the end of the range. Let W be the largest
magnitude of a finite weight, k be 4n rounded up to a power of two, and L = kW / 2, as on
Bellman-Ford's page. The single-source rule asks kW to stay finite. The all-pairs rule asks
k²W to stay finite too, on `i64` below `i64::MAX` and on `f64` at most `f64::MAX`. With three
nodes, k is 16, so the largest `i64` magnitude accepted is 2⁵⁵ − 1. The first rule covers
Floyd-Warshall, the sums along parents and the checks. The second covers Johnson's
reweighted weights, and the two algorithms accept the same instances.

The sum of the distances over all pairs, which the run record holds as its cost, can reach
about n³W / 6 in magnitude, which neither rule bounds. `single_source::distance_sum` adds it
as on Bellman-Ford's page and returns `None` if it overflows.

## The oracle

There is no all-pairs oracle of its own. Tests run `brute_force::shortest_distances`, which
enumerates simple paths, from every node, and compare the matrix with its rows. A negative
cycle that any node reaches makes the oracle report one, and every node is a source, so the
oracle finds every negative cycle.

Tests compare Floyd-Warshall with the oracle, with Johnson and with repeated Bellman-Ford on
small digraphs and graphs with weights from −2 to 3, ties, parallel edges, self-loops and
infinite edges, many with a negative cycle, and with repeated Dijkstra on fractional weights
that are not negative.

## Command line

```sh
cargo run --release -p campion-cli -- path-search all-pairs --algorithm floyd-warshall crates/campion-path-search/tests/fixtures/negative-sp.dimacs
```

```text
status: Feasible
summary: 1
assignment: 0 -1 1 inf inf 0 inf inf inf -2 0 inf 1 0 2 0
```

`campion path-search all-pairs` reads a DIMACS `p sp` file, which may be compressed as
`.gz`, `.xz` or `.zst`. `--algorithm` picks `johnson`, the default, or `floyd-warshall`, and
`--json` prints the run record. The assignment is the row-major distance matrix, with node
ids counted from zero within it, and `inf` where the source cannot reach the target. With
`crates/campion-path-search/tests/fixtures/negative-cycle-sp.dimacs` it prints
`status: Infeasible` and exits with code 3, because the run record has no place for the cycle,
which the library returns. Weights out of range, a sum of distances that overflows and a
matrix that does not fit in memory print an error and exit with code 1.

## Rust

The crate is not published yet, so depend on it by path, or on the facade.

```rust
use campion_graph::{Digraph, NodeId};
use campion_path_search::all_pairs::{Instance, ShortestPathsOutcome};
use campion_path_search::floyd_warshall::shortest_paths;

// Node 1 is cheaper from node 0 by way of node 2, through the negative arc back.
let graph = Digraph::from_edges(3, &[0, 0, 2], &[1, 2, 1])?;
let weights = [4, 1, -2];
let instance = Instance::directed(&graph, &weights)?;

match shortest_paths(&instance)? {
    ShortestPathsOutcome::Optimal(paths) => {
        assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));
        let path = instance.path(&paths, NodeId::new(0), NodeId::new(1));
        assert_eq!(path.map(|edges| edges.len()), Some(2));
    }
    ShortestPathsOutcome::Infeasible { cycle } => {
        assert_eq!(instance.check_negative_cycle(&cycle), Ok(()));
    }
}
```

## Python

`campion.path_search.floyd_warshall` takes a `campion.graph.Digraph` or `Graph` directly,
with a weight per edge. This is the instance of the Rust example, with `float64` weights:

```python
from campion import graph, path_search

# Node 1 is cheaper from node 0 by way of node 2, through the negative arc back.
digraph = graph.Digraph(3, [0, 0, 2], [1, 2, 1])

paths = path_search.floyd_warshall(digraph, [4.0, 1.0, -2.0])
print(paths.distances)
print(paths.parents)
```

```text
[[ 0. -1.  1.]
 [inf  0. inf]
 [inf -2.  0.]]
[[-1  2  1]
 [-1 -1 -1]
 [-1  2 -1]]
```

The ends may be NumPy arrays of any integer dtype or lists of integers. The dtype of the
weights chooses the cost type, which must be `int64` or `float64` in the machine's byte
order, and nothing is cast implicitly. A list becomes the array NumPy gives it. An infinite
weight is `graph.INF` in an `int64` array and `math.inf` in a `float64` array.

An optimal result is an `AllPairsShortestPaths`, whose `distances` and `parents` are Rust's
row-major matrices as read-only n × n arrays, so `distances[source, target]` is a distance.
`distances` has the weights' dtype, and `parents` holds `int64` edge ids, with -1 for none.
A negative cycle is a `NegativeCycle`, as on [Bellman-Ford's
page](path-search-bellman-ford.md#python). The results match Rust's exactly, and on
`float64` they hold only as [Exactness](#exactness) says. Python has no `path` method and no
checker, so to follow or check a result, use the Rust ones.

Everything that Rust's instance refuses raises `ValueError`: the wrong number of weights, a
weight that is NaN or negative infinity, or weights past the [Range](#range), whose largest
`int64` magnitude is 2⁵⁵ − 1 on three nodes. `Rounding` raises `ValueError` too. `TooLarge`
raises `MemoryError`, because the matrices are what cannot be allocated, not an argument
that is wrong. An array that is not one-dimensional raises `ValueError`, and another dtype
`TypeError`, as does a `graph` of neither kind. The solve releases the GIL and runs to
completion.

## C++

`campion::path_search::floyd_warshall` takes the `Digraph` or `Graph` of `campion/graph`
directly, with a weight per edge. This is the instance of the Rust example:

```cpp
#include <campion/graph/Digraph.hpp>
#include <campion/path_search/Int64AllPairsOutcome.hpp>
#include <campion/path_search/free_functions.hpp>

namespace graph = campion::graph;
namespace path_search = campion::path_search;

// Node 1 is cheaper from node 0 by way of node 2, through the negative arc back.
const std::array<uint32_t, 3> sources{0, 0, 2};
const std::array<uint32_t, 3> targets{1, 2, 1};
const std::array<int64_t, 3> weights{4, 1, -2};

auto digraph = graph::Digraph::create(3, sources, targets).ok().value();
auto paths = path_search::floyd_warshall(*digraph, weights).ok().value();
// paths->status() is PathStatus::Optimal. paths->distances() holds 0, -1, 1,
// INF, 0, INF, INF, -2, 0, and paths->parents() -1, 2, 1, -1, -1, -1, -1, 2, -1.
```

An `int64_t` weight span returns an `Int64AllPairsOutcome`, and a `double` span a
`Float64AllPairsOutcome`, and nothing is converted implicitly. An infinite weight is
`graph::INF` in an `int64_t` span and `std::numeric_limits<double>::infinity()` in a
`double` span. No call keeps a span.

The outcome's `status()` is a `PathStatus`. After `Optimal`, `distances()` and `parents()`
are Rust's row-major n × n matrices, so entry `source * n + target` is for the path from
`source` to `target`. `distances()` has the weights' type, and `parents()` holds `int64_t`
edge ids, with -1 for none. After `NegativeCycle`, only `cycle_start()` and `cycle_edges()`
have meaning, as on [Bellman-Ford's page](path-search-bellman-ford.md#c). The spans stay
valid while the outcome lives. The results match Rust's exactly, and on `double` they hold
only as [Exactness](#exactness) says. C++ has no `path` method and no checker, so to follow
or check a result, use the Rust ones.

Each refusal is an error result rather than an exception, a `path_search::PathError`:

- `WeightCount`: the weight span does not have one weight per edge.
- `InvalidWeight`: a `double` weight is NaN or negative infinity.
- `Overflow`: weights past the [Range](#range), whose largest `int64_t` magnitude is
  2⁵⁵ − 1 on three nodes.
- `TooLarge`: the matrices do not fit in memory.
- `Rounding`: rounding on `double` gave a result that fails its check.
- `Panic`: Campion panicked, which is a bug.

The solve runs to completion.

## Measured results

These figures come from `benchmarks/path-search-floyd-warshall.toml`, which has a 60-second
time limit. They were measured at commit `e1adbaf5` on an Apple M1 Max with 10 logical cores
and 64 GiB of memory, running macOS. The time is that of the solve alone, from one run of
each instance. To reproduce them, run this from a clean checkout. The output is evidence, so
it is not committed.

```sh
just bench benchmarks/path-search-floyd-warshall.toml > target/path-search-floyd-warshall.jsonl
```

| Instance | Nodes | Arcs | All-pairs sum | Microseconds |
|---|---:|---:|---:|---:|
| `rooted-gnm-potentials-10-40-2.dimacs` | 10 | 49 | 53830 | 55.333 |
| `rooted-gnm-potentials-100-2500-2.dimacs` | 100 | 2,599 | 1751796 | 2,419.333 |
| `rooted-gnm-potentials-300-22500-2.dimacs` | 300 | 22,799 | 7646608 | 48,803.75 |

All three runs finished with an optimal outcome and no contradiction. The first entry's
known value comes from the oracle. The other two are too large for it, so their known
values are the solver's own results accepted by its checker. Every known value is a
regression value, because the cost is a summary.

`benchmarks/path-search-floyd-warshall.toml` holds three generated dense digraphs from
`rooted_gnm`, a random tree from node 0 with extra random arcs, a quarter of the ordered
pairs on the two larger ones, with weights from 0 to 1000. A potential from 0 to 2000 per node
then turns each weight w of an arc from u to v into w + p(u) − p(v), which makes many weights
and distances negative and leaves every cycle's weight unchanged, so no cycle is negative.
The manifest test checks every result, asserts negative weights and distances, and compares
every instance with Johnson.

## References

- R. W. Floyd, Algorithm 97: Shortest path, Communications of the ACM 5, 1962.
- S. Warshall, A theorem on Boolean matrices, Journal of the ACM 9, 1962.
- S. Hougardy, The Floyd-Warshall algorithm on graphs with negative cycles, Information
  Processing Letters 110, 2010.
