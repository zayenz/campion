# Stoer-Wagner global minimum cut

Maturity: preview. The module is `campion_graph::cut`, reached through the facade as
`campion::graph::cut`, and its id in run records is `graph.stoer_wagner`. Python reaches
it as `campion.graph.global_minimum_cut`, and C++ as `campion::graph::global_minimum_cut`.

## What it does

A cut splits the nodes of a graph into two nonempty sets, and its value is the total
weight of the edges between them. A global minimum cut has the lowest value of all cuts,
with no terminals named.

`cut::Instance::new` takes a `Graph` and a weight per edge, and validates them.
`cut::global_minimum_cut` then returns a `CutOutcome`, which is `Optimal` or `Infeasible`.
An optimal outcome holds a `GlobalCut`:

- `side`: per node, whether it is on the side of the cut that does not hold node 0;
- `value`: the total weight of the edges that cross, summed in ascending id order.

Any `Cost` type serves.

The algorithm is Stoer and Wagner's (1997). A phase starts at the group that holds node 0
and keeps adding the group most strongly attached to those already added. The last group
is then separated from the rest by a minimum cut between the last two, so the phase
records that cut and merges those two. The lightest cut any phase records is a global
minimum.

Contraction lives in a label per node, and the graph never changes. A phase reads the
original arcs through the labels, so parallel edges add up without being merged.
Attachments sit in the crate's four-ary heap, which has no decrease-key, so a phase pushes
each change and skips stale items. For n nodes and m edges this takes O(nm log m) time,
rather than the O(nm + n² log n) of the paper's Fibonacci heap.

It is a free function with no workspace, because nothing calls it in a loop yet.

## Edges and weights

- Parallel edges add up.
- A self-loop is inert. It never crosses a cut, whatever its weight.
- A weight of zero hides an edge, so a solve takes no `View`.
- A disconnected graph has a cut of zero, and so does a graph that only edges of weight
  zero connect. The first phase finds this and stops.

The result is a function of the input, so a repeated call returns the same result.
Permuting the edges can change which of several tied cuts wins. With `i64` the value stays
the same. With `f64` it can differ by rounding.

## Infinite weights

An infinite weight means an edge that may not be cut. If every cut holds such an edge, the
outcome is `Infeasible`, which is exactly when the infinite edges connect all the nodes.
`edges` then holds a spanning tree of infinite edges, in ascending id order.

Infinite edges join their ends into groups before the first phase, so an infinite weight
never enters a sum and no phase can cut such an edge.

## Range and errors

`Cost::plus` saturates, so entry refuses weights that could reach the end of the range,
even when the cut would fit. With T the total of the finite weights of edges that are not
self-loops, 2T must stay finite. The largest `i64` total accepted is 2⁶² − 1. Infinite
weights and self-loops do not count towards T. Every sum of a solve adds distinct finite
edges, so it is at most T. The doubling is a margin for `f64`, whose sums depend on their
order.

`cut::CutError` gives the reason for a refusal:

- `WeightCount`: the slice has the wrong length.
- `InvalidWeight`: a weight is NaN, negative infinity or negative, even on a self-loop.
- `TooFewNodes`: a graph of fewer than two nodes has no cut.
- `Overflow`: the weights are past the range above.

The algorithm runs to completion, so a time limit does not stop it and the runner refuses
a node limit. Through the runner its outcome is optimal or infeasible, and its
`statistics.nodes` is zero, because it counts no search nodes.

## `f64`

The search only adds and compares, so it never meets the drift of adding and then
subtracting. Its sums still round, so it can prefer a cut that is heavier than the
lightest by a rounding error. The result is a true global minimum, and every sum exact,
when the weights are integers with T below 2⁵³. Otherwise "minimum" on this page means
minimum up to rounding.

The reported value is summed in ascending edge id order, as the checker sums it, so the
check of a result repeats exactly whatever the weights are.

## Checking a result

`cut::Instance` reads the raw input and shares nothing with the search. It implements
`campion_core::SolutionChecker`, which confirms that a claim is a cut and recomputes its
value. Both sides must be nonempty, and no infinite edge may cross. This does not prove
the cut minimum: a global cut has no compact witness of that, so a heavier cut passes. The
evidence for minimality is differential. Tests compare the search with the oracle below,
and with the smallest s-t cut from Dinic over all pairs of nodes.

`check_infinite_edges` does prove an infeasible outcome, on `i64` and on `f64` alike,
because it adds nothing. It requires infinite edges that connect all the nodes, which every
cut must cross.

`cut::Violation` gives the reason for a refusal. `check` also refuses a claim whose value
is wrong. Each check takes O(n + m) time.

## The oracle

`campion_graph::brute_force::global_minimum_cut` tries every set of nodes that leaves
node 0 out, and returns the lowest finite value. It returns `None` if an infinite edge
crosses every set. Above `MAX_CUT_NODES`, which is 18 nodes, it returns `TooManyCutNodes`
without searching. It sums for itself rather than through the checker, so a defect in one
cannot hide in the other. It is a library function beside the other oracles, with no
adapter or command of its own.

## When to use it

Use it for the lightest way to split an undirected graph, when no terminals are named. For
a cut between two given nodes, use `flow::maximum_flow`, and on a directed graph use
[Hao-Orlin](graph-hao-orlin.md). Use the oracle in tests and not as a solver.

Faster exact codes exist, such as Nagamochi-Ono-Ibaraki and Hao-Orlin, which also takes an
undirected graph. This one is here because it is simple and deterministic, and the tests
use it to cross-check Hao-Orlin.

## Command line

```sh
cargo run --release -p campion-cli -- graph global-min-cut crates/campion-graph/tests/fixtures/cut-edge.dimacs
```

```text
status: Optimal
cost: 4
assignment: false false true true false false true true
```

`campion graph global-min-cut` reads a DIMACS `p edge` file, which may be compressed as
`.gz`, `.xz` or `.zst`. The file needs an extension, but any extension will do. The `cost`
line gives the cut's value, and the `assignment` line has a flag per node, in file order,
which is true on the side without the file's first node. An edge with no cost has
weight 1, and a cost of `9223372036854775807` is infinite, so that edge may not be cut.

`--algorithm hao-orlin` solves the same file with [Hao-Orlin](graph-hao-orlin.md)
instead, which also reads a `p sp` file as a digraph. Stoer-Wagner, the default, refuses
a `p sp` file.

`--json` prints the run record instead of the summary, and `--help` lists the exit codes.
An infeasible instance prints `status: Infeasible` and exits with code 3. The run record
has no place for the infinite edges, which only the library returns. Weights that are
negative or past the range print an error and exit with code 1, as does a file of fewer
than two nodes or one that cannot be read.

## Rust

The crate is not published yet, so depend on it by path, or on the facade.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_graph::Graph;
use campion_graph::cut::{CutOutcome, Instance, global_minimum_cut};

// Two triangles joined by one light edge.
let graph = Graph::from_edges(6, &[0, 1, 2, 3, 4, 5, 2], &[1, 2, 0, 4, 5, 3, 3])?;
let weights = [5, 5, 5, 5, 5, 5, 1];
let instance = Instance::new(&graph, &weights)?;

let CutOutcome::Optimal(found) = global_minimum_cut(&instance) else {
    panic!("every weight is finite");
};
assert_eq!(found.value, 1);

let claimed = Solution::new(found.side, found.value).unwrap();
assert_eq!(instance.check(&claimed), Ok(()));
```

## Python

`campion.graph.global_minimum_cut` takes a `Graph` and a weight per edge. This is the
instance of the Rust example:

```python
from campion import graph

triangles = graph.Graph(6, [0, 1, 2, 3, 4, 5, 2], [1, 2, 0, 4, 5, 3, 3])

found = graph.global_minimum_cut(triangles, [5, 5, 5, 5, 5, 5, 1])
print(found.value, found.side)
```

```text
1 [False False False  True  True  True]
```

The ends may be NumPy arrays of any integer dtype or lists of integers. The dtype of the
weights chooses the cost type, which must be `int64` or `float64` in the machine's byte
order, and nothing is cast implicitly. A list becomes the array NumPy gives it. An
infinite weight is `graph.INF` in an `int64` array and `math.inf` in a `float64` array.

An optimal result is a `GlobalCut`. `side` is a read-only `bool` array and `value` an
`int` or a `float`, and both match Rust's exactly. On `float64` the cut is minimum only up
to rounding, as [the `f64` section](#f64) says. An infeasible result is an
`InfiniteEdges`, whose `edges` are a read-only `int64` array of the infinite edges that
span the graph, in ascending order.

Everything that Rust refuses raises `ValueError`: an unknown node, ends that do not pair
up, the wrong number of weights, an invalid weight, fewer than two nodes, or weights past
the range. An array that is not one-dimensional does too. Another dtype raises
`TypeError`, as does a `Digraph`, which `algorithm="hao_orlin"` takes instead, as
[Hao-Orlin's page](graph-hao-orlin.md#python) describes. The solve releases the GIL and runs to completion, so
Ctrl-C has no effect until it returns.

## C++

`campion::graph::global_minimum_cut` takes a `Graph` and a span of weights. Given a
`Digraph` it runs [Hao-Orlin](graph-hao-orlin.md#c) instead. This is the instance of the
Rust example:

```cpp
#include <campion/graph/Graph.hpp>
#include <campion/graph/Int64CutOutcome.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

const std::array<uint32_t, 7> sources{0, 1, 2, 3, 4, 5, 2};
const std::array<uint32_t, 7> targets{1, 2, 0, 4, 5, 3, 3};
const std::array<int64_t, 7> weights{5, 5, 5, 5, 5, 5, 1};

auto triangles = graph::Graph::create(6, sources, targets).ok().value();
auto found = graph::global_minimum_cut(*triangles, weights).ok().value();
// found->status() is CutStatus::Optimal, found->value() is 1, and found->side()
// holds false, false, false, true, true and true.
```

`global_minimum_cut` is overloaded on the weights: an `int64_t` span gives an
`Int64CutOutcome`, and a `double` span a `Float64CutOutcome`. Nothing is converted
implicitly. An infinite weight is `graph::INF` in an `int64_t` span and
`std::numeric_limits<double>::infinity()` in a `double` span. No call keeps a span.

An outcome's `status()` is a `CutStatus`. After `Optimal`, `side()` is a span of `bool`
and `value()` the cut's value, both matching Rust's exactly, and `infinite_edges()` is
empty. On `double` the cut is minimum only up to rounding, as [the `f64` section](#f64)
says. After `Infeasible`, `infinite_edges()` holds the infinite edges that span the graph,
in ascending order, `side()` is empty and `value()` is zero. The spans stay valid while
the outcome lives.

Each refusal is an error result rather than an exception:

- `CutError::WeightCount`: the span does not have one weight per edge.
- `CutError::InvalidWeight`: a weight is NaN, negative infinity or negative, even on a
  self-loop.
- `CutError::TooFewNodes`: the graph has fewer than two nodes.
- `CutError::Overflow`: 2T is not finite, with T the total of the finite weights of edges
  that are not self-loops, as [Range and errors](#range-and-errors) describes. The largest
  `int64_t` total accepted is 2⁶² − 1, even when the cut would be smaller.
- `CutError::Panic`: Campion panicked, which is a bug.

The solve runs to completion.

## Measured results

These figures come from `benchmarks/graph-stoer-wagner.toml`, which has a 60-second time limit.
They were measured at commit `5207f0d0` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is evidence, so it
is not committed.

```sh
just bench benchmarks/graph-stoer-wagner.toml > target/graph-stoer-wagner.jsonl
```

| Instance | Nodes | Cut value | Microseconds |
|---|---:|---:|---:|
| `stoer-wagner-4x4-1` | 16 | 60 | 50.500 |
| `stoer-wagner-20x20-1` | 400 | 24 | 49,199.750 |
| `stoer-wagner-40x25-1` | 1,000 | 12 | 495,359.459 |

All three runs finished with an optimal outcome and no contradiction.

The manifest holds three generated rings of cliques: 4 cliques of 4 nodes, 20 of 20 and 40
of 25.

Clique edges weigh 100 to 1000, and the two bridges from each clique to the next weigh 1
to 50. Every node's edges therefore outweigh any two links, so the cut splits the ring in
two. A random graph would not do, because its minimum cut usually lies at the lightest
node, which the first phase finds with no contraction.

The first entry's optimum comes from the oracle. The other two are too large for it, so
their known values are regression values, the solver's own results accepted by its
checker. Agreement with those two catches regressions. The manifest's test also confirms
every optimum with Dinic, from the first node to each other node, because every cut
separates the first node from some node. It asserts that each optimum is below the
lightest cut around one node, which is all a search without contraction can reach.