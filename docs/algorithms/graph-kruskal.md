# Kruskal's minimum spanning forest

Maturity: preview. The module is `campion_graph::spanning`, reached through the
facade as `campion::graph::spanning`, and its id in run records is
`graph.kruskal`. Python reaches it as `campion.graph.minimum_spanning_forest`, and
C++ as `campion::graph::minimum_spanning_forest`.

## What it does

`spanning::minimum_spanning_forest` takes a `Graph` and a slice of weights,
indexed by edge id, and returns a `Forest`: the chosen `edges` in ascending id
order, and their total `weight`. It works with any `Cost` type, such as `i64` or
`f64`, and one graph can serve many weightings.

A spanning forest has one spanning tree per connected component, so a
disconnected graph is an ordinary input. Isolated nodes add no edges.

- An infinite weight forbids its edge, so the edge is absent. Removing it can
  split a component in two. For `i64` the infinite weight is `i64::MAX`.
- A self-loop is inert and never joins a forest, whatever its weight.
- Parallel edges are kept as separate edges, and the cheapest one wins.

The algorithm sorts the usable edges and adds each one that joins two separate
trees, which takes O(m log m) time for m edges. Choosing edges only compares
weights, so no rounding or overflow can change the choice.

## Ties

Edges are ordered by (cost, edge id), and this order is a public guarantee. Ids
are distinct, so the order is strict and the forest it gives is unique. The same
input gives the same edges on every call, and
[Filter-Kruskal](graph-filter-kruskal.md) and [Prim](graph-prim.md) return those
edges too. In `f64`, `0.0` and `-0.0` compare as equal,
so they tie and go by edge id.

Edge ids follow input order, so permuting the input can change which of several
tied edges wins. The forest's weight does not change, except that an `f64` total
can differ by rounding, because it is summed in edge id order.

## Errors

- `ForestError::WeightCount`: the slice does not have one weight per edge.
- `ForestError::InvalidWeight`: an edge's weight is NaN or negative infinity.
- `ForestError::Overflow`: the forest's total does not fit in the cost type.

`Cost::plus` saturates, so the total is summed in two parts: the non-negative
weights, and the magnitudes of the negative ones. A part that reaches the
magnitude of infinity is an overflow, even if the other part would cancel it. In
`i64`, a part may reach at most `i64::MAX - 1`. A forest that holds `i64::MIN`
or `i64::MIN + 1` is therefore an overflow, and the lowest total accepted is
`i64::MIN + 2`. Only the forest is summed, so a heavy edge outside it causes no
error.

A disconnected or empty graph is not an error. A spanning forest always exists,
even if it has no edges and a weight of zero. The algorithm runs to completion,
so a time limit does not stop it and the runner refuses a node limit. The
outcome through the runner is always optimal, never infeasible. Its
`statistics.nodes` is zero, because it does not search.

## Checking a result

`spanning::Instance` borrows a graph and its weights and implements
`campion_core::SolutionChecker`, with a list of edge ids as the assignment. The
forest is its own certificate, so the checker needs nothing else from the
algorithm. It rejects a claim with `spanning::Violation` if an edge is unknown
or infinite, if the edges close a cycle, if they do not join the ends of every
finite edge, or if a swap would lower the total. `check` also rejects a claim
whose cost is wrong.

Minimality uses comparison only. The checker builds no forest of its own, and it
accepts any minimum forest, not only the one the tie rule picks. It sums in edge
id order, however the claim is ordered, so an `f64` total from Kruskal matches
exactly.

## The oracle

`campion_graph::brute_force::minimum_spanning_forest` tries every set of the
right size among the usable edges, and tests compare Kruskal with it. It is
registered as `graph.brute_force` at the experimental level, and it agrees with
Kruskal on whole forests, ties included.

Above `MAX_EDGES`, which is 24 usable edges, it returns `TooManyEdges` without
searching. It also sums all usable edges on entry, so it returns an overflow
error for a heavy edge that Kruskal would ignore. A time limit does not stop it,
and the runner refuses a node limit. Its `f64` total is summed in another order,
so it can differ from Kruskal's by rounding. Its statistics count no nodes
either.

`campion_graph::runner::BruteForce` is its adapter. The command line and
`campion-bench` do not offer it.

## When to use it

Campion's [measured results](#measured-results) cover only sparse random graphs,
so this advice comes from published studies, which disagree on sparse graphs.

| Algorithm | Choose it when |
|---|---|
| Kruskal | The graph is very sparse, up to about 8n edges for n nodes, or you want the plainest algorithm. It is the command line's default. |
| [Filter-Kruskal](graph-filter-kruskal.md) | You have no reason to prefer another. Its authors found it good at every density, losing to Prim only on rather dense graphs. |
| [Prim](graph-prim.md) | The graph is dense or small. It sorts nothing, so it also suits weights that change between calls. |
| [Dense Prim](graph-prim.md#dense-form) | The graph is complete or nearly so and you have a cost matrix, so you need no `Graph`. |

All but dense Prim return the same forest, so the choice affects only the time.
Use the oracle in tests and not as a solver.

## Command line

```sh
cargo run --release -p campion-cli -- graph spanning-forest crates/campion-graph/tests/fixtures/tiny-edge.dimacs
```

```text
status: Optimal
cost: -2
assignment: 1 3
```

`campion graph spanning-forest` reads a DIMACS `p edge` file, which may be
compressed as `.gz`, `.xz` or `.zst`, and solves it with `i64` costs. An edge
with no cost has cost 1. The file needs an extension, but any extension will do.
The `assignment` line lists the forest's edge ids, which count from zero in file
order. Here node 2 has only a self-loop, so it stays alone, and the edge of cost
`9223372036854775807` is infinite, so it is absent.

`--algorithm` chooses `kruskal`, which is the default, `filter-kruskal` or `prim`.
`--json` prints the run record instead of the summary, and `--help` lists the
exit codes. An instance that cannot be read, or a total that overflows, prints
an error and exits with code 1.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with
its `graph` feature.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_graph::spanning::{Instance, minimum_spanning_forest};
use campion_graph::{EdgeId, Graph};

let triangle = Graph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
let weights = [4, 1, 2];

let forest = minimum_spanning_forest(&triangle, &weights)?;
assert_eq!(forest.edges, [EdgeId::new(1), EdgeId::new(2)]);
assert_eq!(forest.weight, 3);

let claimed = Solution::new(forest.edges, forest.weight).unwrap();
assert_eq!(Instance::new(&triangle, &weights)?.check(&claimed), Ok(()));
```

## Python

`campion.graph` builds a graph from a node count and two arrays of edge ends, and
solves it with Kruskal. This is the instance of the Rust example:

```python
from campion import graph

triangle = graph.Graph(3, [0, 1, 2], [1, 2, 0])

forest = graph.minimum_spanning_forest(triangle, [4, 1, 2])
print(forest.edges, forest.weight)
```

```text
[1 2] 3
```

The ends may be NumPy arrays of any integer dtype or lists of integers. The dtype
of the weights chooses the cost type, which must be `int64` or `float64` in the
machine's byte order, and nothing is cast implicitly. A list becomes the array NumPy gives it. To forbid an
edge, use `graph.INF` in an `int64` array and `math.inf` in a `float64` array.

`forest.edges` is a read-only `int64` array, in ascending order, and
`forest.weight` is an `int` or a `float`. The edges match Rust's exactly. A
`float64` total is rounded as it is in Rust, in edge id order.

Everything that Rust refuses raises `ValueError`: an unknown node, ends that do
not pair up, the wrong number of weights, an invalid weight or a total that
overflows. An array that is not one-dimensional does too. Another dtype raises
`TypeError`. The solve releases the GIL and runs to completion, so Ctrl-C has no
effect until it returns. `campion.graph` offers Kruskal alone, since Filter-Kruskal
and Prim return the same forest.

## C++

`campion/graph` builds a `Graph` from a node count and two spans of edge ends,
and solves it with Kruskal. This is the instance of the Rust example:

```cpp
#include <campion/graph/Graph.hpp>
#include <campion/graph/Int64Forest.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

const std::array<uint32_t, 3> sources{0, 1, 2};
const std::array<uint32_t, 3> targets{1, 2, 0};
const std::array<int64_t, 3> weights{4, 1, 2};

auto triangle = graph::Graph::create(3, sources, targets).ok().value();
auto forest = graph::minimum_spanning_forest(*triangle, weights).ok().value();
// forest->edges() holds 1 and 2, and forest->weight() is 3.
```

Ends are `uint32_t` node ids, and edge `i` joins `sources[i]` and `targets[i]`.
`minimum_spanning_forest` is overloaded on the weights: an `int64_t` span gives an
`Int64Forest`, and a `double` span a `Float64Forest`. Nothing is converted
implicitly. To forbid an edge, use `graph::INF` as an `int64_t` weight and
`std::numeric_limits<double>::infinity()` as a `double` weight. `graph::INF` in a
`double` span is an ordinary large number.

`edges()` returns the forest's edge ids as a span of `uint32_t`, in ascending
order, which stays valid while the forest lives. `weight()` returns the total.
The edges match Rust's exactly for both cost types. An `int64_t` total is exact.
A `double` total is rounded as it is in Rust, in edge id order. It is exact when
the forest's weights are integers whose magnitudes sum to less than 2^53. No
call keeps a span, so the caller may change one once the call returns.

Each refusal is an error result rather than an exception:

- `GraphError::UnknownNode`: an end is not below the node count.
- `GraphError::EndpointCounts`: `sources` and `targets` have different lengths.
- `GraphError::TooManyEdges`: there are more than 2^31 - 1 edges.
- `ForestError::WeightCount`: the weight span does not have one weight per edge.
- `ForestError::InvalidWeight`: a weight is NaN or negative infinity.
- `ForestError::Overflow`: the forest's non-negative weights, or the magnitudes
  of its negative weights, sum to the magnitude of infinity or more, even when
  the total would fit, as [Errors](#errors) describes.
- `GraphError::Panic` and `ForestError::Panic`: Campion panicked, which is a bug.
  Nothing is left to discard, because a failed call returns no object.

A disconnected or empty graph is not an error. The solve runs to completion.
`campion::graph` offers Kruskal alone, since Filter-Kruskal and Prim return the
same forest.

## Measured results

These figures come from `benchmarks/graph-kruskal.toml`, which has a 60-second
time limit. They were measured at commit `92d57649` on an Apple M1 Max with 10
logical cores and 64 GiB of memory, running macOS. The time is that of the solve
alone, from one run of each instance. To reproduce them, run this from a clean
checkout. The output is evidence, so it is not committed.

```sh
just bench benchmarks/graph-kruskal.toml > target/graph-kruskal.jsonl
```

| Instance | Forest edges | Weight | Microseconds |
|---|---:|---:|---:|
| `gnm-10-1` | 9 | -1770 | 2.333 |
| `gnm-1000-1` | 999 | -706684 | 137.250 |
| `gnm-50000-1` | 49,980 | -34937715 | 8,554.625 |

All three runs finished with an optimal outcome and no contradiction. The first
entry's optimum comes from the oracle. The other two are too large for it, so
their known values are regression values, Kruskal's own results accepted by its
checker. Agreement with those two catches regressions but does not validate
Kruskal. [Filter-Kruskal](graph-filter-kruskal.md#measured-results) and
[Prim](graph-prim.md#measured-results) find the same forests independently, which
cross-checks the three.