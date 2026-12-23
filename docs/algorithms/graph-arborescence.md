# Minimum arborescence

Maturity: preview. The module is `campion_graph::arborescence`, reached through the facade
as `campion::graph::arborescence`, and its id in run records is `graph.arborescence`.
Python reaches it as `campion.graph.minimum_arborescence`, and C++ as
`campion::graph::minimum_arborescence`.

## What it does

An arborescence from a root gives every other node exactly one edge entering it, so that
following those edges back from any node ends at the root. A minimum arborescence has the
lowest total weight of all arborescences from that root. It is the directed counterpart of
a minimum spanning tree, where direction makes the greedy choices of Kruskal and Prim
fail.

`arborescence::Instance::new` takes a `Digraph`, a weight per edge of any `Cost` type and
a root. `arborescence::minimum_arborescence` returns one of two outcomes:

- `Optimal` holds an `Arborescence`: its `edges` in ascending id order, their `weight`,
  and the `duals` that certify it. On `i64` it is exactly minimum. On `f64` it is an
  arborescence that may be slightly heavier than the lightest, as
  [Exactness](#exactness) explains.
- `Infeasible` holds `unreachable`: every node the root cannot reach, in ascending order.

The algorithm is Tarjan's form of the algorithm of Chu and Liu, Edmonds and Bock, with
heaps merged smaller into larger, in O(n + m log² m) time for n nodes and m edges, so
O(n + m log² n) on a simple graph. The heap is the crate's `FourAryHeap`. It does not
recurse, so cycles nested a million deep need no more of the thread's stack than one
cycle. It runs to completion, so a time limit does not stop it and the runner refuses a
node limit.

The result is the same on every repeated call. Permuting the edges cannot change the
weight on `i64`, but it can change which of several tied arborescences wins: the
(cost, edge id) guarantee of the spanning trees does not hold here.

## Usable arcs

An arc is usable when its weight is finite, it is no self-loop and it does not enter the
root. Only usable arcs exist for the solve, the checks and the oracle.

- **Infinite weights.** An infinite weight makes its arc absent, so a node entered only by
  such arcs, or reached only through them, is unreachable.
- **Negative weights.** Weights can have any sign, with no shift. An arborescence has one
  arc per node but the root, so a cycle of negative weight needs no special care.
- **Self-loops and arcs into the root.** No arborescence can use them, so they do not
  count towards the [range](#range). Their weights need only be valid.
- **Parallel arcs.** Each keeps its own id.

A single node gives no edges and a weight of zero.

## Duals and how cycles appear

Each node starts as a set of its own. The search walks backwards from a set along the
cheapest arc entering it and subtracts that arc's cost from every arc entering the set.
The amount subtracted is the set's dual. If the walk returns to itself, it has found a
cycle of arcs of reduced cost zero, so it contracts them into a new set, which picks its
own cheapest entering arc in turn.

`Duals::sets` records all of this. Entry `v`, for `v` below the node count, is node `v`
alone. Each later entry is a contracted cycle: its members are the entries that name it as
`parent`, and its nodes are the single nodes below it. An entry always comes after its
members. `value` is the set's dual:

- On the root it is zero.
- On another single node it is the weight of the cheapest arc entering it, of any sign.
- On a contracted set it is the reduced cost of the arc entering it, which is zero or more.

Every set selects one arc, so the sets form the forest of selected arcs that Camerini,
Fratta and Maffioli describe. The arcs of the result come from that forest, from the
highest set down: an arc selected by a set still undecided stays, and it replaces the
selection of every set between that arc's head and the set.

Tarjan's paper does something else. It searches all the selected arcs from the root, and
that gives a valid arborescence that can be too heavy, because the arc entering a nested
cycle can leave two simple paths to a node. A test holds a nine-node graph on which such a
search returns weight 27 and the true minimum is 26, whatever order it tries neighbours in.

## Checking a result

`arborescence::Instance` implements `campion_core::SolutionChecker`, with a list of edges
as the assignment and their weight as the cost. It confirms that a claim is an arborescence
and recomputes its weight, and it says nothing about minimality.

`Instance::check_optimal` also takes the `Duals` and proves the claim minimum on `i64`, and
on `f64` as [Exactness](#exactness) says. It reads the raw input and shares nothing with
the search but the rule for a usable arc. A set's value is a credit on every arc entering
it, and an arc's paid amount is the sum of the values of the sets it enters. It requires,
in this order:

1. The claim has n − 1 usable edges, no node is entered twice, and they form no cycle.
2. The sets form a forest. Each parent is a contracted set above its child, each contracted
   set has at least two members, and the root is in no set and has the value zero.
3. Each value is finite, at most 2W in magnitude as [Range](#range) defines W, and not
   negative on a contracted set.
4. No usable arc is paid more than its weight.
5. The values add up to the weight of the claim.

Then any arborescence T′ weighs at least the sum of what its arcs are paid. That sum counts
each set's value once per arc of T′ entering the set. A single node is entered exactly once,
whatever the sign of its value, and a contracted set at least once with a value of zero or
more. So T′ weighs at least the sum of the values, which is the weight of the claim. For
non-negative weights this is the Bock-Fulkerson theorem.

The rule of two members is what keeps this sound. An empty set is entered by nothing, so a
positive value on one would pad the total and let a heavier arborescence pass. The limit
of 2W keeps a check's arithmetic safe, because claimed values are unbounded input. It can
refuse a certificate from another source with larger duals, which is conservative and
never unsound.

A check walks up the forest for each arc, so it takes O(nm) time in the worst case, and far
less when arcs join nearby sets.

`Instance::check_unreachable` proves an infeasible outcome on `i64` and on `f64` alike,
because it adds nothing. An arborescence needs an arc into any set of nodes without the
root, so a set that no usable arc enters rules them all out. The set need not hold every
unreachable node.

A claim is refused with `arborescence::Violation`.

## Exactness

On `i64` every result is exact, and its duals prove it.

The arcs of a result depend only on which arc each set selected, so a solve on `f64` always
returns an arborescence. Rounding can still make a dual slightly negative or a key slightly
wrong, so the arborescence can be slightly heavier than the lightest, and the exact
`check_optimal` can refuse it. There is no tolerance and no clamp.

When the weights are integers and 4nW is below 2⁵³, every value of a solve is an integer
that `f64` holds, so the result is minimum and its own duals prove it, as on `i64`. A check
of other duals is a proof only if their values are integers too, because sums of fractions
can round. Otherwise treat "minimum" as minimum up to rounding and the checks of duals as
advisory.

## Range

`Cost::plus` saturates, so `Instance::new` returns `ArborescenceError::Overflow` for weights
that could reach the end of the range, even when the arborescence would fit. With W the
largest magnitude of a usable weight and k the product of 16 and n rounded up to a power of
two, kW must stay finite. With three nodes the largest `i64` magnitude accepted is 2⁵⁷ − 1,
and `i64::MIN` is refused on a usable arc. The module documentation derives the rule from
the bounds on the duals. Every value stays within 4nW, and the spare factor lets the crate
share one rule with assignment.

`Instance::new` also refuses a wrong number of weights, NaN and negative infinity on any
edge, and a root the graph lacks, which includes every root of a graph with no nodes. After
that a solve cannot fail.

## The oracle

`campion_graph::brute_force::minimum_arborescence_weight` tries every way to give each node
but the root a usable arc entering it, and keeps those that lead every node back to the
root. It returns `None` if a node has no such arc or no choice works. Above
`MAX_ARBORESCENCE_CHOICES`, which is 2²² ways to choose, it returns
`TooManyArborescenceChoices` without searching.

## Command line

```sh
cargo run --release -p campion-cli -- graph arborescence crates/campion-graph/tests/fixtures/tiny-arborescence.dimacs
```

```text
status: Optimal
cost: 13
assignment: 0 2 3 5
```

`campion graph arborescence` reads a DIMACS `p sp` file, which may be compressed as `.gz`,
`.xz` or `.zst`. The file needs an extension, but any extension will do. The `cost` line is
the arborescence's weight, and the `assignment` line gives its edges in ascending order,
counting from zero in file order.

`--root` names the root, numbered from one as in the file, and defaults to the first node.
With `--root 3` the same file gives cost 9 and the edges 2 3 5 8. Note that edges count from
zero there and nodes from one, because a file numbers its nodes and only its order numbers
its edges.

`--json` prints the run record instead of the summary, with the root in
`solver.configuration.root`, and `--help` lists the exit codes. An unreachable node exits
with code 3. A file that cannot be read, a root beyond the file and weights out of range
print an error and exit with code 1, and `--root 0` exits with code 2. `statistics.nodes` is
zero, because it does not search. The run record has no place for the duals or the
unreachable nodes, which the library returns.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`graph` feature.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_graph::arborescence::{ArborescenceOutcome, Instance, minimum_arborescence};
use campion_graph::{Digraph, EdgeId, NodeId};

// Nodes 1 and 2 form a cheap cycle, which the root must break into.
let graph = Digraph::from_edges(3, &[0, 0, 1, 2], &[1, 2, 2, 1])?;
let weights = [5, 7, 1, 1];
let instance = Instance::new(&graph, &weights, NodeId::new(0))?;

let ArborescenceOutcome::Optimal(found) = minimum_arborescence(&instance) else {
    panic!("the root reaches every node");
};
assert_eq!(found.edges, [EdgeId::new(0), EdgeId::new(2)]);
assert_eq!(found.weight, 6);
assert_eq!(instance.check_optimal(&found.edges, &found.duals), Ok(()));

let claimed = Solution::new(found.edges, found.weight).unwrap();
assert_eq!(instance.check(&claimed), Ok(()));
```

## Python

`campion.graph` builds a `Digraph` from a node count and two arrays of edge ends, and
`minimum_arborescence` solves it from a root. This is the instance of the Rust example:

```python
from campion import graph

# Nodes 1 and 2 form a cheap cycle, which the root must break into.
digraph = graph.Digraph(3, [0, 0, 1, 2], [1, 2, 2, 1])

found = graph.minimum_arborescence(digraph, [5, 7, 1, 1], 0)
print(found.weight, found.edges)
print(found.dual_parents, found.dual_values)

print(graph.minimum_arborescence(digraph, [5, 7, 1, 1], 1).nodes)
```

```text
6 [0 2]
[-1  3  3 -1] [0 1 1 4]
[0]
```

The ends may be NumPy arrays of any integer dtype or lists of integers. The root is a node
id counting from zero, as every id in `campion.graph` does, so it is one less than the
command line's `--root`. The dtype of the weights chooses the cost type, which must be
`int64` or `float64` in the machine's byte order, and nothing is cast implicitly. A list
becomes the array NumPy gives it. An infinite weight is `graph.INF` in an `int64` array
and `math.inf` in a `float64` array.

An optimal result is an `Arborescence`. Its `edges` are a read-only `int64` array and its
`weight` an `int` or a `float`, as in Rust. The duals come as two read-only arrays with an
entry per set of Rust's `Duals::sets`: `dual_parents` holds each set's `parent` as
`int64`, with -1 for none, and `dual_values` holds its `value`, with the weights' dtype.
An infeasible result is an `Unreachable`, whose `nodes` are a read-only `int64` array of
Rust's `unreachable`.

The results match Rust's exactly. On `int64` they are exact, and on `float64` they round
as they do in Rust, so an arborescence can be slightly heavier than the lightest and its
duals prove it minimum only as [Exactness](#exactness) says. An `Unreachable` result is
exact on `float64` too. Python has no checker, so to check a result, use the Rust one.

Everything that Rust refuses raises `ValueError`: an unknown node in the graph, ends that
do not pair up, the wrong number of weights, a weight that is NaN or negative infinity on
any edge, a root the graph lacks, or usable weights past the [Range](#range), whose largest
`int64` magnitude is 2⁵⁸ − 1 on two nodes and 2⁵⁷ − 1 on three. Weights on self-loops, on
arcs into the root and infinite weights are exempt from the range, so −(2⁶³ − 1) and −2⁶³
are refused only on a usable arc. A node id or root outside 32 bits, a negative root and an
array that is not one-dimensional raise `ValueError` too. Another dtype raises
`TypeError`, as does a `Graph`. The solve releases the GIL and runs to completion, so
Ctrl-C has no effect until it returns.

## C++

`campion/graph` builds a `Digraph` from a node count and two spans of edge ends, and
`minimum_arborescence` solves it from a root, given a weight per edge. This is the
instance of the Rust example:

```cpp
#include <campion/graph/Digraph.hpp>
#include <campion/graph/Int64ArborescenceOutcome.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

// Nodes 1 and 2 form a cheap cycle, which the root must break into.
const std::array<uint32_t, 4> sources{0, 0, 1, 2};
const std::array<uint32_t, 4> targets{1, 2, 2, 1};
const std::array<int64_t, 4> weights{5, 7, 1, 1};

auto digraph = graph::Digraph::create(3, sources, targets).ok().value();
auto found = graph::minimum_arborescence(*digraph, weights, 0).ok().value();
// found->status() is ArborescenceStatus::Optimal, found->weight() is 6,
// found->edges() holds 0 and 2, found->dual_parents() -1, 3, 3 and -1, and
// found->dual_values() 0, 1, 1 and 4.
```

The root is a node id counting from zero, as every id in `campion::graph` does, so it is
one less than the command line's `--root`. An `int64_t` weight span returns an
`Int64ArborescenceOutcome`, and a `double` span a `Float64ArborescenceOutcome`, and
nothing is converted implicitly. An infinite weight is `graph::INF` in an `int64_t` span
and `std::numeric_limits<double>::infinity()` in a `double` span. No call keeps a span.
Arborescence has no workspace in Rust, so C++ has none either.

The outcome's `status()` is an `ArborescenceStatus`. After `Optimal`, its `edges()` and
`weight()` are Rust's, with the edges as `uint32_t` ids, and `unreachable()` is empty.
The duals come as two spans with an entry per set of Rust's `Duals::sets`:
`dual_parents()` holds each set's `parent` as `int64_t`, with -1 for none, and
`dual_values()` holds its `value`, in the weights' type. After `Infeasible`, only
`unreachable()` has meaning: Rust's `unreachable`, as `uint32_t` ids. The spans stay
valid while the outcome lives.

The results match Rust's exactly. On `int64_t` they are exact, and on `double` they round
as they do in Rust, so an arborescence can be slightly heavier than the lightest and its
duals prove it minimum only as [Exactness](#exactness) says. The status and
`unreachable()` are exact on `double` too. C++ has no checker, so to check a result, use
the Rust one.

Each refusal is an error result rather than an exception, checked in this order:

- `ArborescenceError::WeightCount`: the weight span does not have one weight per edge.
- `ArborescenceError::InvalidWeight`: a weight is NaN or negative infinity, on any edge,
  usable or not.
- `ArborescenceError::UnknownRoot`: the root is not below the node count, which includes
  every root of a digraph with no nodes.
- `ArborescenceError::Overflow`: usable weights past the [Range](#range), whose largest
  `int64_t` magnitude is 2⁵⁸ − 1 on two nodes and 2⁵⁷ − 1 on three or four. Weights on
  self-loops, on arcs into the root and infinite weights are exempt, so `INT64_MIN` and
  `-INT64_MAX` are refused only on a usable arc.
- `ArborescenceError::Panic`: Campion panicked, which is a bug.

`Digraph::create` refuses its input with the `GraphError` values that
[Kruskal's page](graph-kruskal.md#c) lists. The solve runs to completion.

## Measured results

These figures come from `benchmarks/graph-arborescence.toml`, which has a 60-second time limit.
They were measured at commit `ebd987ac` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is evidence, so it
is not committed.

```sh
just bench benchmarks/graph-arborescence.toml > target/graph-arborescence.jsonl
```

| Instance | Nodes | Edges | Weight | Microseconds |
|---|---:|---:|---:|---:|
| `rooted-gnm-12-3.dimacs` | 12 | 29 | −3,270 | 26.708 |
| `rooted-gnm-2000-3.dimacs` | 2,000 | 9,999 | −1,261,461 | 698.625 |
| `rooted-gnm-20000-1.dimacs` | 20,000 | 99,999 | −12,417,683 | 7,999.750 |

All three runs finished with an optimal outcome and no contradiction.

The manifest holds three generated digraphs from `rooted_gnm`, a random tree from node 0
with extra random arcs, with weights from −1000 to 1000. Their seeds give each a cycle
contracted inside a cycle, which the manifest test asserts.

The first entry's weight comes from the oracle. The other two are too large for it, so
their known values are regression values, the solver's own results accepted by its
checker, whose duals prove each one minimum on these integer weights.

## References

- Y. J. Chu and T. H. Liu, On the shortest arborescence of a directed graph, Science Sinica
  14, 1965.
- J. Edmonds, Optimum branchings, Journal of Research of the National Bureau of Standards
  71B, 1967.
- F. Bock, An algorithm to construct a minimum directed spanning tree in a directed network,
  in Developments in Operations Research, 1971.
- D. R. Fulkerson, Packing rooted directed cuts in a weighted directed graph, Mathematical
  Programming 6, 1974.
- R. E. Tarjan, Finding optimum branchings, Networks 7, 1977.
- P. M. Camerini, L. Fratta and F. Maffioli, A note on finding optimum branchings, Networks
  9, 1979.
- M. Böther, O. Kißig and C. Weyand, Efficiently computing directed minimum spanning trees,
  ALENEX 2023.
