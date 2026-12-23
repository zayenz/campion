# Weighted matching on general graphs

Maturity: preview. The module is `campion_graph::matching`, reached through the facade
as `campion::graph::matching`, and its id in run records is `graph.weighted_blossom`.
Python reaches its three modes as `campion.graph.maximum_weight_matching`,
`maximum_cardinality_matching` and `minimum_weight_perfect_matching`, and C++ as
`campion::graph::Int64WeightedMatchingWorkspace`, `Float64WeightedMatchingWorkspace` and
`minimum_weight_perfect_matching`.

## What it does

The solver weighs the edges of any `Graph` and has three modes:

- **Maximum weight.** `matching::maximum_weight_matching` returns a matching of
  greatest weight, of any size. This is the default mode.
- **Maximum cardinality.** `matching::maximum_cardinality_matching` returns a heaviest
  matching among those with the most edges.
- **Minimum perfect.** `matching::minimum_weight_perfect_matching` returns a perfect
  matching of least weight, or reports that none exists. A perfect matching covers
  every node.

On the path 0-1-2-3 with weights 1, 10 and 1, maximum weight takes the middle edge, of
weight 10. Maximum cardinality takes the two outer edges, of weight 2. On the four-cycle
0-1-2-3 with weights 1, 3, 8 and 4 in order around it, minimum perfect takes the second
and fourth edges, of weight 7, and maximum cardinality the other two, of weight 9.

All take a weight per edge, of any `HalvableCost`. That is `i64` for exact results.
With `f64` the result is a valid matching that may be suboptimal, as
[Exactness](#exactness) explains. Each returns:

- `mates`: per node, the arc leaving it along its matched edge, or `None` if it is
  free.
- `edges`: the matched edges in ascending id order.
- `weight`: their total, summed in that order.
- `duals`: the certificate that the checks take.

Maximum cardinality wraps these in a `LargestWeightedMatching`, which adds `barrier`,
the Gallai-Edmonds set of the finite edges. A check that passes with that set proves
the size on `i64`, and on `f64` only as [Checking a result](#checking-a-result) says.

Minimum perfect returns a `PerfectMatchingOutcome`. `Optimal` holds the matching, whose
`weight` is the total of the weights as given and whose `duals` are duals of the negated
weights. `Infeasible` holds `barrier`, the Gallai-Edmonds set of the finite edges, which
proves that no perfect matching exists. A missing perfect matching is an outcome and not
an error, because it answers the question and comes with a proof.

`matching::WeightedMatchingWorkspace` runs the first two modes on buffers that it keeps
between calls. Once warm, it allocates nothing for a graph with no more nodes and no
more edges than it has already seen. Its `duals` method allocates, so a caller who
needs no proof does not pay for one. Minimum perfect has no workspace form, so each call
allocates.

The first two modes are the primal-dual method in the form of Galil's survey. A stage grows
alternating trees from every free node at once. When no tight edge remains to follow,
it moves the duals by the largest step they allow. A tight edge may label a node, close
a blossom or join two trees, and the last of these augments the matching and ends the
stage. A stage that finds no augmenting path is the last.

This takes O(n(n² + m)) time for n nodes and m edges, so O(n³) on a simple graph, and
O(n + m) memory. No step recurses, however deep blossoms nest.

Minimum perfect is a wrapper. It runs Edmonds' algorithm over the finite edges first, in
O(nm α) time, and stops there if that matching is not perfect. Otherwise it negates the
weights and runs maximum cardinality. A largest matching is then perfect, so a heaviest
among the largest is a lightest perfect matching of the weights. It adds no constant to
the weights, so its range is that of the other modes.

`WeightedMatchingWorkspace::stages` returns how many stages the last solve ran, and
`WeightedMatchingWorkspace::blossoms` how many blossoms it closed.

The `matching` module documentation gives the sources and the history of this code.

## Weights and graph shapes

- Weights may be negative or zero. Maximum weight leaves out an edge that would lower
  the total, and maximum cardinality takes one if the size needs it.
- An infinite weight makes its edge absent, so it is never matched and counts for
  nothing in the size of a matching.
- A self-loop is inert, whatever its weight.
- Parallel edges stay distinct, and a matching uses at most one of them. A mate is an
  arc, so it says which one.
- For minimum perfect, a node with only self-loops or absent edges rules out a perfect
  matching. The empty graph has one, of no edges.

The result is a function of the input, so a repeated call returns the same edges.
Permuting the input can change which of several optima comes back. On `i64` the weight
stays the same.

## Exactness

On `i64` every result is exact, and its certificate proves it.

On `f64` a solve rounds. It still returns a valid matching and it always ends, but the
matching may be suboptimal: it can fall short of the optimum, in weight or in size, by
what rounding hides. A permuted input can change the weight by as much. Integer weights
stay exact in `f64` while kW, as [Errors](#errors) defines it, stays below 2⁵³, because
every value in the solve is then an integer that `f64` holds. Otherwise treat the checks
as advisory, as [Checking a result](#checking-a-result) says.

Minimum perfect decides whether a perfect matching exists by counting alone, so its
outcome is exact on `f64`, and an `Optimal` matching is always perfect. Its weight can
fall short in the same way. Where rounding left the solve short of perfect, Edmonds'
algorithm completes the matching. Its duals then need not certify the matching returned,
and the rounded check may accept or refuse them.

## Errors

`WeightError` gives the reason for a refusal:

- `WeightCount`: the list does not have one weight per edge.
- `InvalidWeight`: a weight is NaN or negative infinity.
- `Overflow`: the weights could reach the end of the cost range.

For `Overflow`, write W for the largest magnitude of a weight on an edge that is
neither infinite nor a self-loop, and k for 16n rounded up to a power of two. Then kW
must be finite. On `i64`, W stays below 2⁵⁸ on two nodes, 2⁵⁰ on 512 and 2⁴⁹ on 1000.

Minimum perfect applies this rule to the weights as given, before it negates them, so
`-i64::MAX` and `i64::MIN` give `Overflow`. Negating them would give the infinite weight
of an absent edge, and the edge would silently go. A refusal comes before any verdict
of infeasible.

A graph of 2³¹ nodes or more panics, because a blossom needs an id in a `u32`.

The algorithm runs to completion, so a time limit does not stop it and the runner
refuses a node limit. An empty matching always exists, so the first two modes are always
optimal through the runner, never infeasible. Minimum perfect is infeasible when no
perfect matching exists. Its `statistics.nodes` is zero, because it counts no search
nodes.

## Checking a result

`matching::WeightedInstance` borrows a graph and its weights, and it needs no solver.
Its checks differ in what they prove.

It implements `campion_core::SolutionChecker`, with a list of edge ids as the
assignment and the total weight as the cost. This confirms that the edges are a
matching of that weight. It does not prove the matching optimal.

On `i64`, `WeightedInstance::check_maximum_weight` proves a matching of greatest weight,
from its edges and duals, and `WeightedInstance::check_maximum_cardinality` proves a
heaviest matching among the largest. The second takes the barrier as well, because duals
alone do not prove the size. `WeightedInstance::check_minimum_perfect` proves a perfect
matching of least weight, from its edges and the duals of the negated weights. The module
documentation gives all three arguments in full.

These checks of duals are exact on `i64`. On `f64` they round too, so they are advisory:
they can refuse a good result and accept a bad one. They are a proof only when the
weights, the duals and their sums are integers below 2⁵³.

`WeightedInstance::check_no_perfect_matching` proves an infeasible outcome from its
barrier alone, by the Tutte-Berge bound. It counts nodes and adds no weights, so it is a
proof on `f64` too.

`matching::Violation` gives the reason for a refusal.

## The oracle

`campion_graph::brute_force::maximum_weight_matching`,
`campion_graph::brute_force::maximum_cardinality_matching` and
`campion_graph::brute_force::minimum_perfect_matching` try every set of disjoint edges,
and tests compare the solver with them. Above `MAX_EDGES`, which is 24 candidate
edges, they return `TooManyEdges` without searching.

## When to use it

Use it when edges have weights and the graph may have odd cycles. For an optimal
assignment on a bipartite graph, use the assignment solver. When only the size matters,
use Edmonds, whose O(nm α) bound is far better. Use minimum perfect when every node must
be covered at least cost, as in the odd-node pairing of a route inspection problem. Use
`WeightedMatchingWorkspace` when you solve repeatedly, and the free functions otherwise. Prefer `i64` weights, and scale
fractional weights to integers, unless a near-optimal matching is enough.

## Command line

```sh
cargo run --release -p campion-cli -- graph matching --weighted crates/campion-graph/tests/fixtures/tiny-weighted.dimacs
```

```text
status: Optimal
cost: 10
assignment: 2
```

```sh
cargo run --release -p campion-cli -- graph matching --weighted --max-cardinality crates/campion-graph/tests/fixtures/tiny-weighted.dimacs
```

```text
status: Optimal
cost: 2
assignment: 0 4
```

```sh
cargo run --release -p campion-cli -- graph matching --weighted --perfect crates/campion-graph/tests/fixtures/tiny-perfect.dimacs
```

```text
status: Optimal
cost: 7
assignment: 4 5
```

`campion graph matching --weighted` reads a DIMACS `p edge` file, which may be
compressed as `.gz`, `.xz` or `.zst`. The file needs an extension, but any extension
will do. An edge with no cost has cost 1. Costs are `i64`, so results from the command
line are exact.

The `cost` line gives the matching's weight, which is the problem's objective value.
The problem maximises it, and `--perfect` minimises it. The `assignment` line lists the matched edges' ids, which
count from zero in file order. An edge whose cost is `9223372036854775807` is infinite,
so it is absent. The second edge of this file is infinite, and its ids still count it.

`--max-cardinality` selects the second mode and `--perfect` the third. Each needs
`--weighted`, and they exclude each other. Without `--weighted` the command runs Edmonds
and ignores finite costs.

`--json` prints the run record instead of the summary. The record's
`solver.configuration.mode` is `maximum_weight`, `maximum_cardinality` or
`minimum_perfect`. `--help` lists the exit codes. An instance that cannot be read, or
whose weights are out of range, prints an error and exits with code 1. With `--perfect`,
a graph with no perfect matching prints `status: Infeasible` and exits with code 3. The
run record lists the matched edges, as the other matching commands do. The duals and the
barrier come from the library.

## Rust

The crate is not published yet, so depend on it by path, or on the facade.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_graph::matching::{
    PerfectMatchingOutcome, WeightedInstance, WeightedMatchingWorkspace, maximum_cardinality_matching,
    maximum_weight_matching, minimum_weight_perfect_matching,
};
use campion_graph::{EdgeId, Graph, NodeId};

let path = Graph::from_edges(4, &[0, 1, 2], &[1, 2, 3])?;
let weights = [1, 10, 1];
let instance = WeightedInstance::new(&path, &weights)?;

let heaviest = maximum_weight_matching(&path, &weights)?;
assert_eq!(heaviest.edges, [EdgeId::new(1)]);
assert_eq!(heaviest.weight, 10);
let claimed = Solution::new(heaviest.edges.clone(), heaviest.weight).unwrap();
assert_eq!(instance.check(&claimed), Ok(()));
assert_eq!(instance.check_maximum_weight(&heaviest.edges, &heaviest.duals), Ok(()));

let largest = maximum_cardinality_matching(&path, &weights)?;
let matching = &largest.matching;
assert_eq!(matching.edges, [EdgeId::new(0), EdgeId::new(2)]);
assert_eq!(matching.weight, 2);
assert_eq!(
    instance.check_maximum_cardinality(&matching.edges, &matching.duals, &largest.barrier),
    Ok(())
);

let mut workspace = WeightedMatchingWorkspace::new();
workspace.maximum_weight(&path, &weights)?;
assert_eq!(workspace.weight(), 10);

let cycle = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0])?;
let weights = [1, 3, 8, 4];
let instance = WeightedInstance::new(&cycle, &weights)?;
let PerfectMatchingOutcome::Optimal(perfect) = minimum_weight_perfect_matching(&cycle, &weights)? else {
    panic!("the cycle has a perfect matching");
};
assert_eq!(perfect.edges, [EdgeId::new(1), EdgeId::new(3)]);
assert_eq!(perfect.weight, 7);
assert_eq!(instance.check_minimum_perfect(&perfect.edges, &perfect.duals), Ok(()));

let star = Graph::from_edges(4, &[1, 1, 1], &[0, 2, 3])?;
let weights = [1, 1, 1];
let instance = WeightedInstance::new(&star, &weights)?;
let PerfectMatchingOutcome::Infeasible { barrier } = minimum_weight_perfect_matching(&star, &weights)? else {
    panic!("a star of four nodes has no perfect matching");
};
assert_eq!(barrier, [NodeId::new(1)]);
assert_eq!(instance.check_no_perfect_matching(&barrier), Ok(()));
```

## Python

`campion.graph` builds a `Graph` from a node count and two arrays of edge ends, and
three functions solve it in the three modes. These are the instances of the Rust
example:

```python
from campion import graph

path = graph.Graph(4, [0, 1, 2], [1, 2, 3])
weights = [1, 10, 1]

heaviest = graph.maximum_weight_matching(path, weights)
print(heaviest.weight, heaviest.edges, heaviest.duals.doubled_nodes)

largest = graph.maximum_cardinality_matching(path, weights)
print(largest.matching.weight, largest.matching.edges, largest.barrier)

cycle = graph.Graph(4, [0, 1, 2, 3], [1, 2, 3, 0])
perfect = graph.minimum_weight_perfect_matching(cycle, [1, 3, 8, 4])
print(perfect.weight, perfect.edges)

star = graph.Graph(4, [1, 1, 1], [0, 2, 3])
print(graph.minimum_weight_perfect_matching(star, [1, 1, 1]).nodes)
```

```text
10 [1] [ 0 10 10  0]
2 [0 2] []
7 [1 3]
[1]
```

The ends may be NumPy arrays of any integer dtype or lists of integers. The dtype of the
weights chooses the cost type, which must be `int64` or `float64` in the machine's byte
order, and nothing is cast implicitly. A list becomes the array NumPy gives it. An
infinite weight is `graph.INF` in an `int64` array and `math.inf` in a `float64` array.

`maximum_weight_matching` returns a `WeightedMatching`, with the fields of Rust's. `mates`
and `edges` are read-only `int64` arrays, `weight` is an `int` or a `float`, and `duals`
is a `Duals`. A mate is an arc id, where arc `2e` runs along edge `e` from its first end
to its second and arc `2e + 1` runs back, and -1 marks a free node. `Duals` holds the
certificate as read-only arrays: `doubled_nodes` has twice the dual of each node, with
the weights' dtype, and blossom `i` holds the nodes
`blossom_nodes[blossom_offsets[i]:blossom_offsets[i + 1]]`, as `int64`, with the dual
`blossom_duals[i]`, which is not doubled.

`maximum_cardinality_matching` returns a `LargestWeightedMatching`, whose `matching` is a
`WeightedMatching` and whose `barrier` is a read-only `int64` array.
`minimum_weight_perfect_matching` returns a `WeightedMatching`, whose duals are duals of
the negated weights, or a `Barrier`, whose `nodes` are a read-only `int64` array of
Rust's `barrier`.

The results match Rust's exactly. On `int64` they are exact, and on `float64` they round
as they do in Rust, so a matching can fall short of the optimum and its duals prove it
only as [Exactness](#exactness) says. Whether a perfect matching exists is exact on
`float64` too. Python has no checker, so to check a matching, use the Rust one.

Everything that Rust refuses raises `ValueError`: an unknown node in the graph, ends that
do not pair up, the wrong number of weights, a weight that is NaN or negative infinity,
or weights past the range of [Errors](#errors), which minimum perfect applies before any
verdict. A graph of 2³¹ nodes or more, which panics in Rust, raises `ValueError` in
Python, and so do a node id outside 32 bits and an array that is not one-dimensional.
Another dtype raises `TypeError`, as does a `Digraph`. The solves release the GIL and run
to completion, so Ctrl-C has no effect until they return. Python has no workspace.

## C++

`campion/graph` builds a `Graph` from a node count and two spans of edge ends. A weighted
matching workspace solves it in the first two modes, and `minimum_weight_perfect_matching`
in the third. These are the instances of the Rust example:

```cpp
#include <campion/graph/Graph.hpp>
#include <campion/graph/Int64Duals.hpp>
#include <campion/graph/Int64PerfectMatchingOutcome.hpp>
#include <campion/graph/Int64WeightedMatchingWorkspace.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

const std::array<uint32_t, 3> path_sources{0, 1, 2};
const std::array<uint32_t, 3> path_targets{1, 2, 3};
const std::array<int64_t, 3> weights{1, 10, 1};

auto path = graph::Graph::create(4, path_sources, path_targets).ok().value();
auto workspace = graph::Int64WeightedMatchingWorkspace::create();
workspace->maximum_weight_matching(*path, weights);
// workspace->weight() is 10, workspace->edges() holds 1, and
// workspace->duals()->doubled_nodes() holds 0, 10, 10 and 0.
workspace->maximum_cardinality_matching(*path, weights);
// workspace->weight() is 2, workspace->edges() holds 0 and 2, and
// workspace->barrier() is empty.

const std::array<uint32_t, 4> cycle_sources{0, 1, 2, 3};
const std::array<uint32_t, 4> cycle_targets{1, 2, 3, 0};
const std::array<int64_t, 4> cycle_weights{1, 3, 8, 4};
auto cycle = graph::Graph::create(4, cycle_sources, cycle_targets).ok().value();
auto perfect = graph::minimum_weight_perfect_matching(*cycle, cycle_weights).ok().value();
// perfect->status() is PerfectMatchingStatus::Optimal, perfect->weight() is 7, and
// perfect->edges() holds 1 and 3.
```

A workspace is an opaque handle that keeps Rust's `WeightedMatchingWorkspace` and its last
result, so a caller can reuse it. Once a solve of the same kind has warmed it up, a solve
allocates nothing for a graph with no more nodes and no more edges than one it has solved.
`Int64WeightedMatchingWorkspace` takes `int64_t` weights and
`Float64WeightedMatchingWorkspace` takes `double` ones, and `minimum_weight_perfect_matching`
is overloaded on the weight span. Nothing is converted implicitly. An infinite weight is
`graph::INF` in an `int64_t` span and `std::numeric_limits<double>::infinity()` in a
`double` span. No call keeps a span.

After a solve, the workspace's `mates()`, `edges()`, `weight()`, `barrier()`, `stages()`
and `blossoms()` are Rust's, and `barrier()` is empty after `maximum_weight_matching`.
`mates()` is a span of `int64_t` arc ids, where arc `2e` runs along edge `e` from its
first end to its second and arc `2e + 1` runs back, and -1 marks a free node. `edges()`
and `barrier()` are spans of `uint32_t` ids in ascending order. The spans stay valid until
the next solve or until the workspace is destroyed. Before the first solve they are empty.
`duals()` returns a new `Int64Duals` or `Float64Duals`, and so allocates, as Rust's does.
It holds the certificate: `doubled_nodes()` has twice the dual of each node, and blossom
`i` holds the nodes of `blossom_nodes()` from `blossom_offsets()[i]` up to
`blossom_offsets()[i + 1]`, with the dual `blossom_duals()[i]`, which is not doubled.

`minimum_weight_perfect_matching` returns an `Int64PerfectMatchingOutcome` or a
`Float64PerfectMatchingOutcome`. Its `status()` is a `PerfectMatchingStatus`. After
`Optimal`, its `mates()`, `edges()`, `weight()` and `duals()` are Rust's, the duals being
duals of the negated weights, and `barrier()` is empty. After `Infeasible`, only
`barrier()` has meaning: the Gallai-Edmonds set of the finite edges.

The results match Rust's exactly. On `int64_t` they are exact, and on `double` they round
as they do in Rust, so a matching can fall short of the optimum and its duals prove it
only as [Exactness](#exactness) says. Whether a perfect matching exists is exact on
`double` too. C++ has no checker, so to check a matching, use the Rust one.

Each refusal is an error result rather than an exception, and leaves a workspace's
previous result in place:

- `WeightError::WeightCount`: the weight span does not have one weight per edge.
- `WeightError::InvalidWeight`: a weight is NaN or negative infinity, even on a self-loop.
- `WeightError::Overflow`: weights past the range of [Errors](#errors), whose largest
  `int64_t` magnitude is 2⁵⁸ − 1 on two nodes. `minimum_weight_perfect_matching` applies
  it before it looks for a perfect matching.
- `WeightError::TooManyNodes`: the graph has 2³¹ nodes or more. Rust panics on such a
  graph, so the bridge refuses it first.
- `WeightError::Panic`: Campion panicked, which is a bug. A workspace's results have no
  meaning until its next solve.

`Graph::create` refuses its input with the `GraphError` values that
[Kruskal's page](graph-kruskal.md#c) lists. The solves run to completion.

## Measured results

These figures come from `benchmarks/graph-weighted-blossom.toml`, which has a 60-second time limit.
They were measured at commit `489592a5` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is evidence, so it
is not committed.

```sh
just bench benchmarks/graph-weighted-blossom.toml > target/graph-weighted-blossom.jsonl
```

| Instance | Nodes | Edges | Weight | Microseconds |
|---|---:|---:|---:|---:|
| `weighted-blossom-4x3-1.dimacs` | 12 | 16 | 45 | 25.875 |
| `weighted-blossom-200x5-1.dimacs` | 1,000 | 2,400 | 3836 | 9,032.917 |
| `weighted-blossom-800x5-1.dimacs` | 4,000 | 9,600 | 15381 | 221,533.500 |

All three runs finished with an optimal outcome and no contradiction.

The manifest holds three generated rings of cliques with 12, 1,000 and 4,000 nodes. It
measures maximum weight mode, because a manifest has no solver parameters, and tests
cover the other two modes, so those were not measured. The large rings use cliques of
five nodes and weights of 1 to 10, because odd cliques close far more blossoms than random
graphs do.

The O(n³) bound is a worst case, and these instances grow more slowly. Trial runs on
an uncommitted checkout took about four times as long for twice the nodes on random
graphs of five edges per node, from 1,000 to 16,000 nodes, so close to n². In the table,
four times the nodes on the rings took about 25 times as long, so close to n²·³. The
manifest stops at 4,000 nodes so that its test can run in a debug build. It finishes well inside
the time limit, with room for larger graphs. Timing at larger sizes belongs in divan.

The first entry's optimum comes from the oracle. The other two are too large for it, so
their known values are regression values, the solver's own results accepted by its
checker. Agreement with those two catches regressions. The manifest's test also solves
each entry through the library and checks the recorded edges against the duals, which
proves the weight optimal because the manifest runs on `i64`, and it asserts that every
entry closes a blossom.