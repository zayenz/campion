# Bellman-Ford shortest paths

Maturity: preview. The module is `campion_path_search::bellman_ford`, reached through the
facade as `campion::path_search::bellman_ford`, and its id in run records is
`path-search.bellman_ford`. Python reaches it as `campion.path_search.bellman_ford`, and C++
as `campion::path_search::bellman_ford`.

## What it does

The Bellman-Ford algorithm finds the shortest paths from one source to every node of a graph
whose weights may be negative. If the source reaches a cycle of negative total weight, no
shortest paths exist, and it returns that cycle instead.

It shares the instance, the result, the range rule and the distance check with
[Dijkstra's algorithm](path-search-dijkstra.md), in `campion_path_search::single_source`.
`single_source::Instance::directed` takes a `Digraph`, a weight per edge of any `Cost` type
and a source, and `Instance::undirected` takes a `Graph`, whose edges can be used both ways.
`bellman_ford::shortest_paths` returns a `ShortestPathsOutcome`, or `bellman_ford::Rounding`
on `f64` when rounding breaks the result, as [Exactness](#exactness) explains:

- `Optimal(ShortestPaths)` holds `distances`, each node's distance from the source indexed by
  node id and infinity for a node the source cannot reach, and `parents`, each node's parent
  edge. Following parents back from a node traces a shortest path from the source. The
  distances are also feasible potentials: every usable arc between nodes at finite distances
  has a reduced weight that is not negative, which is what the check confirms.
- `Infeasible { cycle }` holds a `single_source::NegativeCycle`: a `start` node and the
  `edges` of the cycle in order, the first leaving the start and the last entering it. The
  source reaches the cycle, and its total weight is negative.

A negative cycle is an outcome with a witness, not an error. Either outcome has passed its
check before the solve returns it. On `i64` the distances and the cycle are exact. On `f64`
they are subject to rounding, as [Exactness](#exactness) explains.

Each pass relaxes every edge in id order, the first end to the second and, for an undirected
edge, then back. A lowered distance takes effect at once, so a later edge in the same pass
sees it. A pass that lowers nothing ends the solve. Without a negative cycle that happens by
pass n, so the solve takes O(nm) time for n nodes and m edges, and fewer passes when the
edge order follows the paths. The solve runs to completion, so a time limit does not stop it
and the runner refuses a node limit. It is a free function with no workspace.

## Negative cycles

If pass n still lowers a distance, the source reaches a negative cycle. After k passes each
distance is at most the least sum along a walk of at most k arcs, so the lowered node's
distance is below every sum along a walk of at most n − 1 arcs. Each node's distance is at
least its parent's distance plus the parent edge's weight. A path of parents from that node
back to the source would therefore be such a walk with a sum at most the node's distance,
which cannot be, so its parents run into a cycle within n steps. On `i64` a cycle among the
parents always has a negative total: when the edge that closed it was relaxed, its tail's
distance plus the weights around the cycle came out below the head's distance before. The
solve follows the parents n steps, which lands on the cycle, and returns it from there.

The solve also stops as soon as a distance falls below −L, with L from [Range](#range). A
path of parents back to the source has a sum above −L, so that node's parents run into a
cycle too. This stop is what keeps the arithmetic in range. Without it, many parallel edges
around a negative cycle could lower a distance by mW in a single pass, and n passes could
reach nmW.

A negative cycle that the source cannot reach does not affect its paths and is ignored. An
undirected edge of negative weight is a negative cycle, there and back, so the witness
holds the edge twice. A self-loop of negative weight is a cycle of one edge.

## Ties and determinism

On `i64` the outcome is a function of the input: permuting the edges leaves every distance,
and whether the source reaches a negative cycle, unchanged. On `f64` returned distances are
still the least path sums in its arithmetic, so two edge orders that both give shortest
paths give the same distances. But rounding can make one order give shortest paths and
another a negative cycle or `Rounding`. The parents and the cycle found depend on the edge
order: each node keeps the edge that last lowered its distance. A repeated call returns the
same result.

## Checking a result

`Instance::check_shortest_paths` is the check of Dijkstra's page, with the same six steps.
In exact arithmetic, feasible potentials with the source at zero prove that the source
reaches no negative cycle: around such a cycle the inequalities add up to a total weight of
at least zero. On `f64` rounding can break that sum, as [Exactness](#exactness) shows. The
check
accepts distances of either sign up to L in magnitude. `Instance` implements
`campion_core::SolutionChecker` with `ShortestPaths` as the assignment, recomputing the sum of
the finite distances as the cost.

`Instance::check_negative_cycle` confirms a `NegativeCycle` from the input alone. It
requires, in this order:

1. At least one edge and at most n, as many as a simple cycle can have.
2. A start that is a node of the graph.
3. Edges of the graph with finite weights, each usable from the node where the one before it
   ends, the first from the start and the last back into it. An edge of a `Digraph` is
   usable from its source only.
4. Weights whose sum, added from zero in cycle order, is below zero.
5. A start that the source reaches by usable arcs of finite weight, which a breadth-first
   search over the graph's arcs confirms.

A claim is refused with `single_source::CycleViolation`. On `i64` a passed check proves that
no shortest paths exist.

## Exactness

On `i64` every sum is exact, so every result is exact, both checks are proofs, and the solve
never returns `Rounding`.

On `f64` a solve adds weights in path order, rounding each time. A returned distance is the
least such sum over all paths from the source, so it is optimal in the arithmetic of `f64`
and can differ from the exact distance by rounding. There is no tolerance and no clamp.

Rounding can also decide whether a cycle is negative, in either direction. With arcs
(0, 1, 10¹⁶) and (1, 1, −1), the distances 0 and 10¹⁶ pass the distance check, because
10¹⁶ − 1 rounds to 10¹⁶, and the self-loop passes the cycle check too. So on `f64` both
checks hold in the arithmetic of `f64` only. A sum along the parents can also round
differently from a sum around a cycle from zero. With arcs (0, 1, 0.1), (1, 2, 0.4) and
(2, 1, −0.4), the last arc lowers node 1 from 0.1 to 0.09999999999999998 and the next pass
is quiet, so the parents of nodes 1 and 2 point at each other around a cycle of weight zero.
A pass can also lower the source's distance, or the cycle found can fail its check.

So the solve runs the check on its result before it returns it: the distance check on
shortest paths, or the cycle check on a cycle, each in O(n + m) time. If the check fails, it
returns `bellman_ford::Rounding`, which only `f64` can give. A returned result has therefore
passed its check, in the arithmetic of `f64`.

With integer weights and kW at most 2⁵³, with k and W from [Range](#range), every sum that a
solve, the oracle, or a check of integer distances computes is an integer of at most that
magnitude. Each is then exact, so everything said for `i64` holds. That excludes the sum of
the distances, which can reach about n²W / 2. It is exact when the distances are integers
and the sum of their magnitudes is at most 2⁵³.

## Range

`Cost::plus` saturates, so `Instance::directed` and `Instance::undirected` return
`PathError::Overflow` for weights that could reach the end of the range. Let W be the largest
magnitude of a finite weight of any edge, self-loops and edges the source cannot reach
included, or zero if no weight is finite. Let k be 4n rounded up to a power of two, and
L = kW / 2. Then kW must stay finite: on `i64` below `i64::MAX`, and on `f64` at most
`f64::MAX`. With three nodes, k is 16, so the most negative `i64` weight accepted is
−(2⁵⁹ − 1), and −2⁵⁹ and `i64::MIN` are refused. Then −kW is above the lowest value of either
type, so the rule covers negative sums.

The rule covers every sum the solve computes:

- A distance falls only, and a node first gets a finite distance by one arc from a node that
  had one before it. So the i-th node to get one has a distance of at most a sum of i
  weights, which is below 2nW ≤ L, on `f64` too.
- The solve stops once a distance falls below −L.
- So every distance it adds a weight to is within L of zero, and every sum within L + W ≤ kW.

A check refuses a claimed distance above L in magnitude and a cycle of more than n edges, so
its sums stay within L + W, and a cycle's sum below 2nW. Without a negative cycle, a shortest
distance is the sum along a simple path, below L in magnitude, so every true distance passes.

The sum of the distances, which the run record holds as its cost, can reach about n²W / 2 in
magnitude, which this rule does not bound. `single_source::distance_sum` adds it in two
parts, the distances that are not below zero and the magnitudes of the negative ones, each in
node order. It returns `None` if either part reaches infinity, even if the parts would
cancel, and otherwise the first part minus the second.

## The oracle

`campion_path_search::brute_force::shortest_distances`, the oracle of Dijkstra's page, takes
negative weights too. An arc from the end of a path back to a node on it closes a cycle, and
every simple cycle that the source reaches is closed this way. If the path's sum plus the
arc's weight is below the sum up to that node, the cycle is negative, and the oracle returns
`BruteForceError::NegativeCycle`. On `i64` that verdict is exact. On `f64` the comparison
rounds as a search does, so the verdict holds in the arithmetic of `f64` only: rounding can
make a cycle of zero weight look negative or hide a negative one, and the oracle can then
disagree with Bellman-Ford, which may return `Rounding` instead.

Tests compare Bellman-Ford with the oracle on small digraphs and graphs with weights from −2
to 3, ties, parallel edges, self-loops and infinite edges, about half of them with a negative
cycle, and with Dijkstra on generated graphs whose weights are not negative, on `i64` and on
`f64`.

## Command line

```sh
cargo run --release -p campion-cli -- path-search shortest-paths --algorithm bellman-ford crates/campion-path-search/tests/fixtures/negative-sp.dimacs
```

```text
status: Feasible
summary: 0
assignment: 0 -1 1 inf
```

`campion path-search shortest-paths --algorithm bellman-ford` reads a DIMACS `p sp` file,
which may be compressed as `.gz`, `.xz` or `.zst`, as Dijkstra's command does, with the same
`--source` and `--json` options. With
`crates/campion-path-search/tests/fixtures/negative-cycle-sp.dimacs` it prints
`status: Infeasible` and exits with code 3, because the run record has no place for the cycle,
which the library returns. Weights out of range, a sum of distances that overflows and a
source beyond the file print an error and exit with code 1.

## Rust

The crate is not published yet, so depend on it by path, or on the facade.

```rust
use campion_graph::{Digraph, NodeId};
use campion_path_search::bellman_ford::{ShortestPathsOutcome, shortest_paths};
use campion_path_search::single_source::Instance;

// An arc back from node 1 to node 2 closes a cycle of weight -1.
let graph = Digraph::from_edges(3, &[0, 0, 2, 1], &[1, 2, 1, 2])?;
let weights = [4, 1, -2, 1];
let instance = Instance::directed(&graph, &weights, NodeId::new(0))?;

match shortest_paths(&instance)? {
    ShortestPathsOutcome::Optimal(paths) => {
        assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));
    }
    ShortestPathsOutcome::Infeasible { cycle } => {
        assert_eq!(instance.check_negative_cycle(&cycle), Ok(()));
    }
}
```

## Python

`campion.path_search.bellman_ford` takes a `campion.graph.Digraph` or `Graph` directly, with
a weight per edge and a source. This is the instance of the Rust example, and then the same
graph with the cycle made positive:

```python
from campion import graph, path_search

# An arc back from node 1 to node 2 closes a cycle of weight -1.
digraph = graph.Digraph(3, [0, 0, 2, 1], [1, 2, 1, 2])

found = path_search.bellman_ford(digraph, [4, 1, -2, 1], 0)
print(type(found).__name__, found.start, found.edges)

found = path_search.bellman_ford(digraph, [4, 1, -2, 3], 0)
print(found.distances, found.parents)
```

```text
NegativeCycle 1 [3 2]
[ 0 -1  1] [-1  2  1]
```

The ends may be NumPy arrays of any integer dtype or lists of integers, and a node id counts
from zero, so the source is one less than the command line's `--source`. The dtype of the
weights chooses the cost type, which must be `int64` or `float64` in the machine's byte
order, and nothing is cast implicitly. A list becomes the array NumPy gives it. An infinite
weight is `graph.INF` in an `int64` array and `math.inf` in a `float64` array.

An optimal result is a `ShortestPaths`, as on [Dijkstra's
page](path-search-dijkstra.md#python): read-only `distances` of the weights' dtype and
`parents` as `int64` edge ids, with -1 for none. A negative cycle is a result too, a
`NegativeCycle` whose `start` is an `int` and whose `edges` are a read-only `int64` array in
cycle order, as in Rust. They match Rust's exactly, and on `float64` they hold only as
[Exactness](#exactness) says. Python has no checker, so to check a result, use the Rust one.

Everything that Rust refuses raises `ValueError`, as on Dijkstra's page but for negative
weights, which are allowed. Rust's `Rounding` raises `ValueError` too, so on `float64` a
result that fails its check never reaches Python. Another dtype raises `TypeError`, as does
a `graph` of neither kind. The solve releases the GIL and runs to completion, so Ctrl-C has
no effect until it returns.

## C++

`campion::path_search::bellman_ford` takes the `Digraph` or `Graph` of `campion/graph`
directly, with a weight per edge and a source. This is the instance of the Rust example, and
then the same graph with the cycle made positive:

```cpp
#include <campion/graph/Digraph.hpp>
#include <campion/path_search/Int64ShortestPathsOutcome.hpp>
#include <campion/path_search/free_functions.hpp>

namespace graph = campion::graph;
namespace path_search = campion::path_search;

// An arc back from node 1 to node 2 closes a cycle of weight -1.
const std::array<uint32_t, 4> sources{0, 0, 2, 1};
const std::array<uint32_t, 4> targets{1, 2, 1, 2};
const std::array<int64_t, 4> negative{4, 1, -2, 1};
const std::array<int64_t, 4> positive{4, 1, -2, 3};

auto digraph = graph::Digraph::create(3, sources, targets).ok().value();
auto cycle = path_search::bellman_ford(*digraph, negative, 0).ok().value();
// cycle->status() is PathStatus::NegativeCycle, cycle->cycle_start() is 1, and
// cycle->cycle_edges() holds 3 and 2.
auto paths = path_search::bellman_ford(*digraph, positive, 0).ok().value();
// paths->status() is PathStatus::Optimal, paths->distances() holds 0, -1 and 1, and
// paths->parents() -1, 2 and 1.
```

A node id counts from zero, as every id in `campion::graph` does, so the source is one less
than the command line's `--source`. An `int64_t` weight span returns `Int64` results, and a
`double` span `Float64` ones, and nothing is converted implicitly. An infinite weight is
`graph::INF` in an `int64_t` span and `std::numeric_limits<double>::infinity()` in a
`double` span. No call keeps a span.

The outcome's `status()` is a `PathStatus`. After `Optimal`, `distances()` and `parents()`
are as on [Dijkstra's page](path-search-dijkstra.md#c), and `cycle_edges()` is empty. After
`NegativeCycle`, only `cycle_start()` and `cycle_edges()` have meaning: Rust's cycle, as
`uint32_t` ids in cycle order. The spans stay valid while the outcome lives. The results
match Rust's exactly, and on `double` they hold only as [Exactness](#exactness) says.
Bellman-Ford has no workspace in Rust, so C++ has none either, and no checker, so to check a
result, use the Rust one.

Each refusal is an error result rather than an exception, a `path_search::PathError`:
`WeightCount`, `InvalidWeight`, `UnknownSource` and `Overflow` as on Dijkstra's page, with
negative weights allowed, `Rounding` where Rust returns it, so on `double` a result that
fails its check never reaches C++, and `Panic` for a bug. The solve runs to completion.

## Measured results

These figures come from `benchmarks/path-search-bellman-ford.toml`, which has a 60-second
time limit. They were measured at commit `e1adbaf5` on an Apple M1 Max with 10 logical cores
and 64 GiB of memory, running macOS. The time is that of the solve alone, from one run of
each instance. To reproduce them, run this from a clean checkout. The output is evidence, so
it is not committed.

```sh
just bench benchmarks/path-search-bellman-ford.toml > target/path-search-bellman-ford.jsonl
```

| Instance | Nodes | Arcs | Distance sum | Microseconds |
|---|---:|---:|---:|---:|
| `rooted-gnm-potentials-10-2.dimacs` | 10 | 29 | 128 | 3.083 |
| `rooted-gnm-potentials-2000-2.dimacs` | 2,000 | 9,999 | 1999022 | 454.709 |
| `rooted-gnm-potentials-20000-2.dimacs` | 20,000 | 99,999 | 26071827 | 4,767.625 |

All three runs finished with an optimal outcome and no contradiction. The first entry's
known value comes from the oracle. The other two are too large for it, so their known
values are the solver's own results accepted by its checker. Every known value is a
regression value, because the cost is a summary.

`benchmarks/path-search-bellman-ford.toml` holds three generated digraphs from `rooted_gnm`,
a random tree from node 0 with extra random arcs, with weights from 0 to 1000. A potential
from 0 to 2000 per node then turns each weight w of an arc from u to v into w + p(u) − p(v),
which makes many weights and some distances negative and leaves every cycle's weight
unchanged, so no cycle is negative. The extra arcs come in random order, so a pass in edge
order carries the distances only part of the way: the two larger instances need nine passes.
The manifest test asserts negative weights and distances, and that one instance needs at
least eight passes.

## References

- R. Bellman, On a routing problem, Quarterly of Applied Mathematics 16, 1958.
- L. R. Ford, Network flow theory, RAND paper P-923, 1956.
- E. F. Moore, The shortest path through a maze, Proceedings of the International Symposium on
  the Theory of Switching, 1959.
- B. V. Cherkassky and A. V. Goldberg, Negative-cycle detection algorithms, Mathematical
  Programming 85, 1999.
