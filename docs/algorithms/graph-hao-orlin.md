# Hao-Orlin directed global minimum cut

Maturity: preview. The function is `campion_graph::cut::hao_orlin`, reached through
the facade as `campion::graph::cut::hao_orlin`, and its id in run records is
`graph.hao_orlin`. Python reaches it as `campion.graph.global_minimum_cut` with
`algorithm="hao_orlin"`, and C++ as `campion::graph::global_minimum_cut` on a `Digraph`.

## What it does

A cut of a digraph splits the nodes into two nonempty sets, and its value is the total
capacity of the arcs that leave the first set for the second. A global minimum cut has the
lowest value of all cuts, with no terminals named. Unlike an undirected cut, a directed cut
has a direction: the arcs into a set can weigh far more or less than the arcs out of it.

`cut::Network::directed` takes a `Digraph` and a capacity per edge, and validates them.
`cut::Network::undirected` takes a `Graph` instead, on which an edge crosses whenever its
ends are on different sides. `cut::hao_orlin` then returns the `CutOutcome` that
[Stoer-Wagner](graph-stoer-wagner.md) returns, `Optimal` or `Infeasible`. An optimal
outcome holds a `GlobalCut`:

- `side`: per node, whether it is in the second set, the one the crossing edges enter;
- `value`: the total capacity of the edges that cross, summed in ascending id order.

Node 0 may be on either side. Any `Cost` type serves.

The algorithm is Hao and Orlin's (1994). It finds every cut that keeps node 0 in the first
set for the price of one maximum flow, by push-relabel with the highest label first, as
[push-relabel](graph-push-relabel.md) runs it. The source set starts as node 0. Once no
node but the sink holds excess, the sink's side of a minimum cut between them is known, so
the phase records it, moves the sink into the source set and picks the next sink. Labels
never decrease from one phase to the next, which bounds the work by that of one flow,
O(n²√m) time for n nodes and m edges. Nodes that can no longer reach the sink go dormant in
layers rather than up to the top label, as in LEMON's design, and wake when the awake nodes
run out. On a digraph a second run on reversed residuals finds the cuts that keep node 0 in
the second set. On a graph the two runs would agree, so one suffices.

The `campion_graph::cut` module documentation describes the phases, the three rules that
set nodes aside, and why every label stays below the node count.

It is a free function with no workspace, because nothing calls it in a loop yet.

## Edges and capacities

- Parallel edges add up.
- A self-loop is inert. It never crosses a cut, whatever its capacity.
- A capacity of zero hides an edge.
- A set of nodes that no edge of positive capacity leaves has a cut of zero. On a digraph
  that includes a set that arcs only enter, even when the digraph is strongly connected
  through arcs of capacity zero.

On a graph the value is the one Stoer-Wagner finds, though the side can differ between tied
cuts. The result is a function of the input, so a repeated call returns the same result.
Permuting the edges can change which of several tied cuts wins. With `i64` the value stays
the same. With `f64` it can differ by rounding.

## Infinite capacities

An infinite capacity means an edge that may not be cut. If every cut holds such an edge,
the outcome is `Infeasible`. On a digraph that is exactly when the infinite arcs connect
every node to every other, and on a graph when the infinite edges connect all the nodes.

Excess must stay finite, so the search handles infinite capacities in three steps:

1. A breadth-first search along infinite arcs runs forward from node 0 and backward into
   it. If both reach every node, the outcome is `Infeasible`, and `edges` holds the edges of
   the two searches' trees, in ascending id order.
2. Otherwise the nodes the forward search misses, or else those the backward search
   reaches, are a set that no infinite arc enters. Its cut is the first candidate, and ties
   go to it.
3. The runs then count each infinite capacity as 2T, where T is the total of the finite
   capacities of edges that are not self-loops. The candidate's cut is at most T, so no cut
   through an infinite edge can beat it.

The reported value is recomputed with the true capacities, so it never holds a stand-in.

## Range and errors

`Cost::plus` saturates, so entry refuses capacities that could reach the end of the range,
even when the cut would fit. Let T' be T plus 2T for each infinite edge that is not a
self-loop: the total that the runs see. Then 4T' must stay finite. Every excess is at most
T', and every residual and every sum of a cut at most 2T'; the last doubling is a margin
for `f64`. With no infinite edge the largest `i64` total accepted is 2⁶¹ − 1, half of what
Stoer-Wagner accepts.

`cut::CutError` gives the reason for a refusal, with the variants that Stoer-Wagner uses:
`WeightCount`, `InvalidWeight`, `TooFewNodes` and `Overflow`.

The algorithm runs to completion, so a time limit does not stop it and the runner refuses
a node limit. Through the runner its outcome is optimal or infeasible, and its
`statistics.nodes` is zero.

## `f64`

The search pushes, and so subtracts, as push-relabel does. It uses no tolerance and it
terminates: a push moves the smaller of an excess and a residual, and whichever set the
amount reaches exact zero, while the other stays positive. Rounding can make it prefer a
cut that is heavier than the lightest by a little. The result is a true global minimum,
and every sum exact, when the capacities are integers with 2T' below 2⁵³. Otherwise
"minimum" on this page means minimum up to rounding.

## Checking a result

`cut::Network` reads the raw input and shares nothing with the search. It implements
`campion_core::SolutionChecker`, which confirms that a claim is a cut and recomputes its
value: both sides must be nonempty, and no infinite edge may cross. That does not prove the
cut minimum, because a global cut has no compact witness of that, so a heavier cut passes.

`check_infinite_edges` proves an infeasible outcome, because it adds nothing. On a digraph
it requires infinite arcs that make the digraph strongly connected, and on a graph infinite
edges that connect all the nodes.

The evidence for minimality is differential. On small generated digraphs with parallel
edges, self-loops, zero and infinite capacities, the tests compare the search with
`brute_force::directed_global_minimum_cut`, which tries every set of up to
`MAX_CUT_NODES` nodes. On small generated graphs of the same kind, and on larger graphs,
they compare it with Stoer-Wagner. On larger digraphs they compare it with the least Dinic
cut from node 0 to every other node and back. They also check that permuting the edges
keeps the value. Results on the small generated networks and the larger digraphs must also
pass the checker.

## Command line

```sh
cargo run --release -p campion-cli -- graph global-min-cut crates/campion-graph/tests/fixtures/cut-sp.dimacs --algorithm hao-orlin
```

```text
status: Optimal
cost: 4
assignment: true true true false false false
```

`campion graph global-min-cut` runs Stoer-Wagner unless `--algorithm hao-orlin` asks for
this solver. Hao-Orlin reads a DIMACS `p sp` file as a digraph, with each arc's length as
its capacity, or a `p edge` file as a graph, as Stoer-Wagner does. Either may be compressed
as `.gz`, `.xz` or `.zst`. A capacity of `9223372036854775807` is infinite. The
`assignment` line has a flag per node, in file order, which is true on the side the
crossing arcs enter.

`--json` prints the run record instead of the summary. An infeasible instance prints
`status: Infeasible` and exits with code 3. Capacities that are negative or past the
range print an error and exit with code 1, as does a file of fewer than two nodes or one
that cannot be read.

## Rust

The crate is not published yet, so depend on it by path, or on the facade.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_graph::Digraph;
use campion_graph::cut::{CutOutcome, Network, hao_orlin};

// Strong arcs from node 0 round a cycle, and weak arcs back into node 0.
let graph = Digraph::from_edges(3, &[0, 1, 2, 1], &[1, 2, 0, 0])?;
let capacities = [5, 5, 1, 3];
let network = Network::directed(&graph, &capacities)?;

let CutOutcome::Optimal(found) = hao_orlin(&network) else {
    panic!("every capacity is finite");
};
// Only the arc from node 2 to node 0 enters nodes 0 and 1.
assert_eq!(found.value, 1);
assert_eq!(found.side, [true, true, false]);

let claimed = Solution::new(found.side, found.value).unwrap();
assert_eq!(network.check(&claimed), Ok(()));
```

## Python

`campion.graph.global_minimum_cut` runs Stoer-Wagner unless `algorithm="hao_orlin"` asks
for this solver, which takes a `Digraph` or a `Graph` and a capacity per edge. This is the
instance of the Rust example:

```python
from campion import graph

digraph = graph.Digraph(3, [0, 1, 2, 1], [1, 2, 0, 0])

found = graph.global_minimum_cut(digraph, [5, 5, 1, 3], "hao_orlin")
print(found.value, found.side)
```

```text
1 [ True  True False]
```

The dtype of the capacities chooses the cost type, which must be `int64` or `float64` in
the machine's byte order, and nothing is cast implicitly. An infinite capacity is
`graph.INF` in an `int64` array and `math.inf` in a `float64` array. An optimal result is
a `GlobalCut`, whose `side` is a read-only `bool` array that is true on the side the
crossing edges enter, and whose `value` is an `int` or a `float`. An infeasible result is
an `InfiniteEdges`, whose `edges` are a read-only `int64` array of the infinite edges, in
ascending order, along which every node reaches every other. Both match Rust's exactly.
Python has no checker, so to check a result, use Rust's.

Everything that Rust refuses raises `ValueError`, as [Range and errors](#range-and-errors)
lists, and so does an array that is not one-dimensional or an unknown algorithm. Another
dtype raises `TypeError`, as does a `graph` of neither kind. The solve releases the GIL and
runs to completion.

## C++

`campion::graph::global_minimum_cut` runs this solver when it is given a `Digraph` and a
span of capacities, and Stoer-Wagner when it is given a `Graph`. This is the instance of
the Rust example:

```cpp
#include <campion/graph/Digraph.hpp>
#include <campion/graph/Int64CutOutcome.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

const std::array<uint32_t, 4> sources{0, 1, 2, 1};
const std::array<uint32_t, 4> targets{1, 2, 0, 0};
const std::array<int64_t, 4> capacities{5, 5, 1, 3};

auto digraph = graph::Digraph::create(3, sources, targets).ok().value();
auto found = graph::global_minimum_cut(*digraph, capacities).ok().value();
// found->status() is CutStatus::Optimal, found->value() is 1, and found->side()
// holds true, true and false.
```

An `int64_t` span gives an `Int64CutOutcome` and a `double` span a `Float64CutOutcome`,
the outcomes of [Stoer-Wagner](graph-stoer-wagner.md#c), and nothing is converted
implicitly. An infinite capacity is `graph::INF` in an `int64_t` span and
`std::numeric_limits<double>::infinity()` in a `double` span. After `Optimal`, `side()`
is true on the side the crossing edges enter and `value()` is the cut's value. After
`Infeasible`, `infinite_edges()` holds the infinite edges, in ascending order, along which
every node reaches every other, `side()` is empty and `value()` is zero. Both match
Rust's exactly. C++ has no checker, so to check a result, use Rust's.

Each refusal is a `CutError` result rather than an exception: `WeightCount`,
`InvalidWeight`, `TooFewNodes` and `Overflow`, as [Range and errors](#range-and-errors)
lists them, and `Panic` if Campion panicked, which is a bug. The solve runs to
completion.

## Measured results

`benchmarks/graph-hao-orlin.toml` holds three generated directed rings of cliques, of 4
cliques of 4 nodes, 20 of 20 and 40 of 25, in which each edge is two opposite arcs with
their own capacities: 100 to 1000 inside a clique and 1 to 50 between cliques. The first
optimum comes from the oracle, and the other two are regression values from the solver's
checked results. The manifest's test solves each entry again, checks each cut, asserts that
it is lighter than any cut into or out of one node, and confirms its value with Dinic from
the first node to every other node and back. `just crosscheck` compares each value with
SciPy's maximum flows in the same way.

The figures below come from `benchmarks/graph-hao-orlin.toml`, which has a 60-second time
limit. They were measured at commit `efe2ecd0` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is
evidence, so it is not committed.

```sh
just bench benchmarks/graph-hao-orlin.toml > target/graph-hao-orlin.jsonl
```

| Instance | Nodes | Cut value | Microseconds |
|---|---:|---:|---:|
| `hao-orlin-4x4-1` | 16 | 25 | 129.416 |
| `hao-orlin-20x20-1` | 400 | 24 | 13,220.584 |
| `hao-orlin-40x25-1` | 1,000 | 19 | 32,569.333 |

All three runs finished with an optimal outcome and no contradiction.

## References

- J. Hao and J. B. Orlin, A faster algorithm for finding the minimum cut in a directed
  graph, Journal of Algorithms 17(3), 1994.
- The `hao_orlin.h` of the LEMON library, under the Boost licence, whose dormant layers are
  the model here. The design is followed, and no code is ported.
- C. S. Chekuri, A. V. Goldberg, D. R. Karger, M. S. Levine and C. Stein, Experimental
  study of minimum cut algorithms, SODA 1997, which found Hao-Orlin robust across
  families.
