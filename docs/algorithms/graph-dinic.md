# Dinic maximum flow and minimum s-t cuts

Maturity: preview. The module is `campion_graph::flow`, reached through the facade as
`campion::graph::flow`, and its id in run records is `graph.dinic`. Python reaches it as
`campion.graph.maximum_flow`, and C++ as `campion::graph::Int64FlowWorkspace` and
`Float64FlowWorkspace`.

## What it does

A flow sends as much as it can from a source node to a sink node, keeping every edge
within its capacity and every other node in balance. An s-t cut is a set of nodes that
holds the source and not the sink, and its value is the total capacity of the edges
that cross it. The largest flow and the smallest cut have the same value, and one solve
finds both.

`flow::Instance::directed` takes a `Digraph`, a capacity per edge and the two terminals,
and `flow::Instance::undirected` takes a `Graph` in the same way. Both validate their
input. `flow::maximum_flow` then returns a `FlowOutcome`, which is `Optimal` or
`Infeasible`. An optimal outcome holds a `MaximumFlow`:

- `flows`: per edge, the net flow along its forward arc;
- `value`: the net flow out of the source;
- `closest_to_source` and `closest_to_sink`: per node, whether it is on the source side
  of each closest minimum cut;
- `is_cut_unique`: whether exactly one set of nodes gives a minimum cut;
- `phases`: how many blocking flows the search pushed.

Any `Cost` type serves.

`flow::FlowWorkspace` is the same solve for a caller that repeats it. Once a solve has
warmed it up, it allocates nothing for a network with no more nodes and no more edges
than it has seen, and a result replaces the one before it. After an infeasible solve
only `infinite_path` has meaning.

The algorithm is Dinitz's. Each phase labels the nodes with their distance from the
source along arcs with residual capacity, then pushes a blocking flow along arcs that
climb one level. For n nodes and m edges this takes O(n²m) time, and
O(min(n^(2/3), √m) m) on unit capacities. No step recurses.

Residuals live in the workspace, indexed by `ArcId`, and `a.rev()` is the reverse of arc
`a`. A directed edge starts at its capacity and 0, and an undirected one at its capacity
on both arcs. Flows are kept per edge rather than read from the residuals, because both
residuals of an undirected infinite edge stay infinite and say nothing of its flow.

The `flow` module documentation cites Dinitz (1970) and his own account of the original
version and Even's version (2006).

## Edges and capacities

- A directed edge carries flow from its first end to its second.
- An undirected edge carries flow either way, up to its capacity. A negative flow runs
  from its second end to its first.
- A self-loop is inert. It carries no flow and never crosses a cut, whatever its
  capacity.
- Parallel edges stay distinct, each with its own flow.
- A capacity of zero hides an edge, so a solve takes no `View`.
- With no path from the source to the sink, the value and every flow are zero.

The result is a function of the input, so a repeated call returns the same result.
Permuting the edges can change the flows and which cuts tie. With `i64` the value stays
the same. With `f64` it can differ by rounding.

## Minimum cuts

The minimum cuts of a network are closed under union and intersection, so one lies
inside all the others and one contains them all. The cut closest to the source is the
set of nodes the source reaches along arcs with residual capacity. The cut closest to
the sink is the complement of the nodes that reach the sink along such arcs.

Uniqueness is defined on sets of nodes: `is_cut_unique` says that exactly one set attains
the minimum, which is when these two sets are equal. An isolated node therefore makes the
cut not unique, because it can lie on either side while the same edges cross.

## Infinite capacities

An infinite capacity means an edge that may not be cut. If every s-t cut holds such an
edge, the outcome is `Infeasible`, which is exactly when a path of infinite arcs runs
from the source to the sink. `path` holds a shortest such path. On a `Digraph` only
forward arcs count, so a path of infinite arcs that runs the wrong way proves nothing.

One search along infinite arcs settles this before the first phase, so a stand-in for
infinity never enters a sum.

## Range and errors

`Cost::plus` saturates, so entry refuses capacities that could reach the end of the
range, even when the flow would fit. With T the total of the finite capacities of edges
that are not self-loops, 4T must stay finite. The largest `i64` total accepted is
2⁶¹ − 1. Infinite capacities and self-loops do not count towards T. The arithmetic of a
solve needs 2T to be finite, because an undirected residual can reach twice its capacity.
The second doubling is a margin for `f64`, whose sums depend on their order.

`flow::FlowError` gives the reason for a refusal:

- `CapacityCount`: the slice has the wrong length.
- `InvalidCapacity`: a capacity is NaN, negative infinity or negative, even on a
  self-loop.
- `UnknownNode`: a terminal is not a node of the graph, which is always so with zero
  nodes.
- `SameTerminals`: the source and the sink are one node.
- `Overflow`: the capacities are past the range above.

The algorithm runs to completion, so a time limit does not stop it and the runner refuses
a node limit. Through the runner its outcome is optimal or infeasible, and its
`statistics.nodes` is zero, because it counts no search nodes.

## `f64`

The search uses no tolerance, and it terminates. The arc that limits a path reaches exact
zero, because x − x = 0. A positive residual never rounds to zero, because a − b ≠ 0 when
a ≠ b, and the phases depend only on which residuals are positive.

Rounding can leave a flow that breaks conservation or a capacity by a little, and a flow
and a cut whose values differ. The closest cuts and `is_cut_unique` follow exact zeros of
the residuals, so rounding can change them too.

The checks below compare exactly, so with `f64` they are advisory. They can refuse a good
result and accept a bad one. They are a proof only when the capacities, the flows and
their sums are integers below 2⁵³. Integer capacities with 2T below 2⁵³ keep the search
itself exact.

## Checking a result

`flow::Instance` reads the raw input and shares nothing with the search. It has three
checks, and these differ in what they prove.

It implements `campion_core::SolutionChecker`. This confirms that a claim is a feasible
flow and recomputes its value, in the order the solver sums it. It does not prove the flow
maximum: a blocking flow that no augmenting path along forward arcs can extend passes.

`check_cut` does prove it, on `i64` always and on `f64` only as the section above says. It
takes the flows and a set of nodes, confirms that the flow is feasible and that the set
separates the terminals, and requires the cut's value to equal the flow's. The proof is
weak duality. The net flow across any cut equals the flow's value, and it is at most the
cut's capacity, so every flow is worth at most every cut. A feasible flow and a cut of
equal value are therefore both optimal.

`check_path` proves an infeasible outcome, under the same condition for `f64`. It requires
a nonempty walk from the source to the sink along arcs of infinite capacity, which every
cut must cross. The backward arc of a directed edge has capacity zero.

`flow::Violation` gives the reason for a refusal. `check` also refuses a claim whose value
is wrong. The check takes O(n + m) time.

## The oracle

`campion_graph::brute_force::minimum_cut` tries every set of nodes that holds the source
and not the sink, and tests compare the solver with it. It returns a `CutSummary`: the
minimum value, the intersection and the union of the source sides of all minimum cuts, and
how many sets attain it. It returns `None` if an infinite edge crosses every set. Above
`MAX_CUT_NODES`, which is 18 nodes, it returns `TooManyCutNodes` without searching. It sums
for itself rather than through the checker, so a defect in one cannot hide in the other. It
is a library function beside the other oracles, with no adapter or command of its own.

## When to use it

Use it for a maximum flow or a minimum s-t cut, on either kind of graph. For a matching,
use `matching::maximum_bipartite_matching`, which needs no network built around the graph.
Use the oracle in tests and not as a solver.

## Command line

```sh
cargo run --release -p campion-cli -- graph max-flow crates/campion-graph/tests/fixtures/flow-max.dimacs
```

```text
status: Optimal
cost: 5
assignment: 3 2 1 2 3
```

`campion graph max-flow` reads a DIMACS `p max` file, which may be compressed as `.gz`,
`.xz` or `.zst`. It runs Dinic, the default of `--algorithm`, and `--algorithm
push-relabel` runs [push-relabel](graph-push-relabel.md) on the same file instead. The file needs an extension, but any extension will do. The `cost` line
gives the flow's value, and the `assignment` line lists the flow on each arc, in file
order. A capacity of `9223372036854775807` is infinite, so that arc may not be cut.

`--json` prints the run record instead of the summary, and `--help` lists the exit codes.
An infeasible instance prints `status: Infeasible` and exits with code 3. The run record
has no place for the path, which only the library returns, or for the cuts, which a reader
can rebuild from the flow. Capacities past the range print an error and exit with code 1,
as does an instance that cannot be read.

## Rust

The crate is not published yet, so depend on it by path, or on the facade.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_graph::flow::{FlowOutcome, Instance, maximum_flow};
use campion_graph::{Digraph, NodeId};

let graph = Digraph::from_edges(4, &[0, 0, 1, 1, 2], &[1, 2, 2, 3, 3])?;
let capacities = [3, 2, 1, 2, 3];
let instance = Instance::directed(&graph, &capacities, NodeId::new(0), NodeId::new(3))?;

let FlowOutcome::Optimal(found) = maximum_flow(&instance) else {
    panic!("every capacity is finite");
};
assert_eq!(found.value, 5);
assert_eq!(instance.check_cut(&found.flows, &found.closest_to_source), Ok(()));

let claimed = Solution::new(found.flows, found.value).unwrap();
assert_eq!(instance.check(&claimed), Ok(()));
```

## Python

`campion.graph` builds a `Digraph` or a `Graph` from a node count and two arrays of edge
ends, and `maximum_flow` solves it with Dinic, unless its `algorithm` asks for
[push-relabel](graph-push-relabel.md#python). This is the instance of the Rust example:

```python
from campion import graph

network = graph.Digraph(4, [0, 0, 1, 1, 2], [1, 2, 2, 3, 3])

found = graph.maximum_flow(network, [3, 2, 1, 2, 3], 0, 3)
print(found.value, found.flows)
print(found.closest_to_source, found.closest_to_sink)
```

```text
5 [3 2 1 2 3]
[ True False False False] [ True  True  True False]
```

The ends may be NumPy arrays of any integer dtype or lists of integers. The dtype of the
capacities chooses the cost type, which must be `int64` or `float64` in the machine's byte
order, and nothing is cast implicitly. A list becomes the array NumPy gives it. An
infinite capacity is `graph.INF` in an `int64` array and `math.inf` in a `float64` array.

An optimal result is a `MaximumFlow`, with the fields of Rust's. `flows` is a read-only
array of the capacities' dtype, the two closest cuts are read-only `bool` arrays, `value`
is an `int` or a `float`, `is_cut_unique` is a `bool` and `phases` an `int`. They match
Rust's exactly, and on `float64` they round as they do in Rust, so a cut proves the flow
maximum only as [the `f64` section](#f64) says. An infeasible result is an
`InfinitePath`, whose `arcs` are a read-only `int64` array of arc ids: arc `2e` runs along
edge `e` from its first end to its second, and arc `2e + 1` runs back. Python has no
checker, so to check a flow, use the Rust one.

Everything that Rust refuses raises `ValueError`: an unknown node in the graph or as a
terminal, ends that do not pair up, the wrong number of capacities, an invalid capacity,
one node as both terminals, or capacities past the range. A node id outside 32 bits and an
array that is not one-dimensional do too. Another dtype raises `TypeError`, as does a
`graph` of neither kind. The solve releases the GIL and runs to completion, so Ctrl-C has
no effect until it returns.

## C++

`campion/graph` builds a `Digraph` or a `Graph` from a node count and two spans of edge
ends, and a flow workspace solves it with Dinic, unless a last `FlowAlgorithm` argument
asks for [push-relabel](graph-push-relabel.md#c). This is the instance of the Rust example:

```cpp
#include <campion/graph/Digraph.hpp>
#include <campion/graph/Int64FlowWorkspace.hpp>

namespace graph = campion::graph;

const std::array<uint32_t, 5> sources{0, 0, 1, 1, 2};
const std::array<uint32_t, 5> targets{1, 2, 2, 3, 3};
const std::array<int64_t, 5> capacities{3, 2, 1, 2, 3};

auto network = graph::Digraph::create(4, sources, targets).ok().value();
auto workspace = graph::Int64FlowWorkspace::create();
auto status = workspace->maximum_flow(*network, capacities, 0, 3).ok().value();
// status is FlowStatus::Optimal, workspace->value() is 5, and workspace->flows()
// holds 3, 2, 1, 2 and 3.
```

A workspace is an opaque handle that keeps Rust's `FlowWorkspace`, its push-relabel
counterpart and the last result, so a caller can reuse it, and once each algorithm it runs
has warmed it up it allocates nothing for a network no larger than one it has solved. `Int64FlowWorkspace` takes `int64_t` capacities and
`Float64FlowWorkspace` takes `double` ones, and nothing is converted implicitly.
`maximum_flow` is overloaded on the graph: a `Digraph` carries flow along each edge, and a
`Graph` either way. An infinite capacity is `graph::INF` in an `int64_t` span and
`std::numeric_limits<double>::infinity()` in a `double` span. No call keeps a span.

`maximum_flow` returns a `FlowStatus`. After `Optimal`, the workspace's `flows()`,
`value()`, `closest_to_source()`, `closest_to_sink()`, `is_cut_unique()` and `phases()`
are Rust's fields, and `infinite_path()` is empty. After `Infeasible`, only
`infinite_path()` has meaning: the arc ids of the path, as `uint32_t`, where arc `2e` runs
along edge `e` from its first end to its second and arc `2e + 1` runs back. The spans stay
valid until the next solve or until the workspace is destroyed. The results match Rust's
exactly, and on `double` they round as they do in Rust, so a cut proves the flow maximum
only as [the `f64` section](#f64) says. C++ has no checker, so to check a flow, use the
Rust one.

Each refusal is an error result rather than an exception, and leaves the workspace's
previous result in place:

- `FlowError::CapacityCount`: the span does not have one capacity per edge.
- `FlowError::InvalidCapacity`: a capacity is NaN, negative infinity or negative, even on
  a self-loop.
- `FlowError::UnknownNode`: a terminal is not below the node count.
- `FlowError::SameTerminals`: the source and the sink are one node.
- `FlowError::Overflow`: 4T is not finite, with T the total of the finite capacities of
  edges that are not self-loops, as [Range and errors](#range-and-errors) describes. The
  largest `int64_t` total accepted is 2⁶¹ − 1, even when the flow would be smaller.
- `FlowError::Panic`: Campion panicked, which is a bug. The workspace's results have no
  meaning until its next solve.

`Digraph::create` refuses its input with the `GraphError` values of `Graph::create`, which
[Kruskal's page](graph-kruskal.md#c) lists. The solve runs to completion.

## Measured results

These figures come from `benchmarks/graph-dinic.toml`, which has a 60-second time limit.
They were measured at commit `5207f0d0` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is evidence, so it
is not committed.

```sh
just bench benchmarks/graph-dinic.toml > target/graph-dinic.jsonl
```

| Instance | Edges | Flow value | Microseconds |
|---|---:|---:|---:|
| `dinic-4x4-1` | 44 | 1281 | 35.541 |
| `dinic-30x30-1` | 2,670 | 9004 | 2,749.083 |
| `dinic-100x100-1` | 29,900 | 29706 | 86,432.458 |

All three runs finished with an optimal outcome and no contradiction.

The manifest holds three generated grid networks of 4 × 4, 30 × 30 and 100 × 100 nodes,
with capacities from 1 to 1000.

The source feeds the first column and the last column feeds the sink, along infinite
edges, so every finite cut lies inside the grid and every instance is feasible. Edges run
right and both ways between rows, and none runs left. A random directed graph would not
do, because its minimum cut usually lies at a terminal, which needs few phases and undoes
nothing.

The first entry's optimum comes from the oracle. The other two are too large for it, so
their known values are regression values, the solver's own results accepted by its
checker. Agreement with those two catches regressions. The manifest's test also solves
each entry again through the library and checks both closest cuts, which prove the value
optimal. For the two larger entries it asserts more than ten phases, and that a search
that never undoes a push falls short of the optimum.