# k-best assignments

Maturity: preview. The function is `campion_graph::assignment::k_best_assignments`,
reached through the facade as `campion::graph::assignment::k_best_assignments`, and its
id in run records is `graph.k_best_assignment`. Python reaches it as
`campion.graph.k_best_assignments`, and C++ as `campion::graph::k_best_assignments`.

## What it does

An assignment is a matching of a bipartite graph that covers every node of its smaller
side, as for [minimum-cost assignment](graph-assignment.md). This solver lists the k
cheapest distinct assignments, in non-decreasing order of cost. That suits problems that
want alternatives to the best assignment, such as multiple-hypothesis tracking, or a
search that must skip assignments that a later test rejects.

`assignment::k_best_assignments` takes a `Graph`, its `Sides`, a cost per edge and k, and
returns an `AssignmentOutcome`, `Optimal` or `Infeasible`. An optimal outcome holds a list
of at most k `CostedAssignment`s, each with:

- `edges`: the chosen edges, in ascending id order;
- `cost`: their total cost, summed in ascending id order.

Two assignments are distinct when their sets of edges differ. So parallel edges give
distinct assignments: with two edges between the same nodes, at costs 1 and 4, the
assignment that uses the dearer one is listed too, at a cost 3 higher. The least-cost
solver only ever uses the cheapest of such edges.

The input means what it means for minimum-cost assignment. Rectangular input is allowed,
and on a tie the left side counts as the smaller side. An infinite cost forbids its pair,
a self-loop is inert, costs may be negative, and any `Cost` type serves. If fewer than k
assignments exist, the list holds them all, and that is not an error. If none exists,
the outcome is `Infeasible` whatever k is, with a Hall violator that
`Instance::check_violator` accepts. With no node on the smaller side the one assignment is
empty, and k = 0 gives an empty list.

## The algorithm

The search is Murty's partitioning. A subproblem forces some edges and forbids others.
Its costs are those of the instance with each forbidden edge infinite, and each other edge
at an end of a forced edge infinite, parallel edges included. So its complete assignments
are exactly those of the instance that use every forced edge and no forbidden one.

The root is the whole instance. Once the optimal assignment of a subproblem is listed,
write e_1 to e_n for its edges that the subproblem does not force, in ascending id order.
Child t forbids e_t and forces e_1 to e_(t−1). The children share no assignment, and
together they hold every assignment of the parent but the listed one, because another one
lacks some e_t, and the first such t names its child. A priority queue of subproblems
yields them in order of cost.

Two refinements keep each step cheap:

1. **Bounds from forced-pair costs.** A child enters the queue with a lower bound, and is
   solved only when it comes first. A child's assignment gives e_t's end on the smaller
   side another edge, which avoids the ends on the larger side of e_1 to e_(t−1), so it
   costs at least the least forced cost in the parent of such an edge. One run of the
   assignment workspace's [forced-pair costs](graph-assignment.md#forced-pair-costs)
   bounds every child of a parent at once, and the bound of the first child is exact. A
   solved candidate is listed only when no candidate in the queue can cost less.
2. **Re-solving from the parent.** A child's costs only rise from its parent's, so it is
   solved from the matching and potentials of its parent's assignment, as Miller, Stone
   and Cox propose, by the same repair as the workspace's
   [reoptimisation](graph-assignment.md#workspaces-and-reoptimisation). Forbidding e_t
   frees its pair, so one shortest augmenting path search usually completes the
   assignment.

For r nodes on the smaller side, n nodes and m edges, each listed assignment costs
O(r(m + r²)) for its forced-pair costs and the bounds of its at most r children, and each
child solved costs O(m) plus its searches. So the whole takes O(kr(m + r²)) time, which is
O(kN³) on a dense square graph of N nodes a side. The queue holds at most kr candidates,
so memory is O(kr(n + k)). One assignment workspace serves every solve, and the function
is free, with no workspace of its own, because nothing calls it in a loop yet.

## Results

On equal costs, a solved subproblem comes before an unsolved one, and then the one that
entered the queue first, so the order of equal costs is deterministic but follows the
search. A repeated call returns the same list. The list of costs is a function of the
input, unchanged by permuting the edges, though another order can list other assignments
of equal cost.

Each cost is exact with `i64`. Entry builds an `assignment::Instance`, so it refuses what
the least-cost solver refuses, as `AssignmentError`: a wrong number of costs, NaN or
negative infinity, sides that do not fit, and costs past the
[range](graph-assignment.md#range-and-errors) of that solver. A subproblem only raises costs to
infinity, so that check covers every subproblem. With `f64` the costs can round, as they
can in a single solve, so the result is advisory.

The algorithm runs to completion, so a time limit does not stop it and the runner refuses
a node limit. Through the runner it finds k = 10 assignments by default, since a manifest
has no solver parameters, and the record's solver configuration holds k as `k`. Its
recorded cost is the sum of the costs of the listed assignments, a summary, so the record
shows a list, also one of fewer than k assignments, as feasible, without a bound, and an
instance without an assignment as infeasible. A sum that
overflows `i64` is an error, which the runner reports as a failed solve. Its certificate
lists each assignment in order, as its number of edges and then its edge ids, and its
`statistics.nodes` is zero.

## Checking a result

`Instance::check_k_best` reads the raw input and shares nothing with the search. It takes
the list of assignments and returns their costs when all of these hold:

1. Each entry is a complete assignment.
2. No two entries have the same set of edges.
3. Each entry's cost, summed in ascending id order, is no less than the one before.

It refuses a list that breaks one of them, naming the entry, as a `KBestViolation`.

So the checker validates the list, but it does **not** prove that the list holds the k
cheapest assignments, or that a shorter list holds every one. The listed assignments
together with a lower bound for each remaining child of the partition would form such a
certificate, but that is design inference that no checker confirms yet. The rank of the
list rests on comparisons with oracles instead. The tests compare the whole list of costs
with `brute_force::k_best_assignment_costs`, which tries every assignment, parallel edges
apart, on small generated multigraphs with self-loops, forbidden pairs, ties and negative costs,
square and rectangular, for several k up to more than exist. Every list there passes the
checker, and every infeasible outcome passes `check_violator`. Other tests check that
permuting the edges keeps the list of costs, that assignments differing only in a parallel
edge are listed apart, and that the checker refuses incomplete, repeated and out-of-order
lists. `just crosscheck` compares the whole list of costs with an exhaustive enumeration
in Python on the manifest's 8 × 8 entry, as [Measured results](#measured-results) says.

## Command line

```sh
cargo run --release -p campion-cli -- graph k-best-assignment crates/campion-graph/tests/fixtures/k-best-asn.dimacs
```

```text
status: Feasible
summary: 15
assignment: 2 0 2 2 1 2 2 3 4
```

`campion graph k-best-assignment` reads a DIMACS `p asn` file, which may be compressed as
`.gz`, `.xz` or `.zst`, as `campion graph assignment` does. An `n` line puts a node on the
left side, and a cost of `9223372036854775807` is infinite. `-k` or `--k` sets k, at least
one, and is 10 by default. The `summary` line holds the sum of the costs, and the
`assignment` line each assignment's edge count and then its edge ids, counted from zero in
file order. In this file arcs 0 and 1 join the same nodes at costs 1 and 4, so the
assignments are arcs 0 and 2 at 3, arcs 1 and 2 at 6, and arcs 3 and 4 at 6, which sum to
15.

`--json` prints the run record instead of the summary. An infeasible instance prints
`status: Infeasible` and exits with code 3. Costs past the range, a sum that overflows and
a file that cannot be read print an error and exit with code 1.

## Rust

The crate is not published yet, so depend on it by path, or on the facade.

```rust
use campion_graph::assignment::{AssignmentOutcome, Instance, k_best_assignments};
use campion_graph::{EdgeId, Graph, Sides};

// Edges 0 and 1 join nodes 0 and 2 at different costs.
let graph = Graph::from_edges(4, &[0, 0, 1, 0, 1], &[2, 2, 3, 3, 2])?;
let sides = Sides::new(&graph, vec![false, false, true, true])?;
let costs = [1_i64, 4, 2, 3, 3];

let AssignmentOutcome::Optimal(found) = k_best_assignments(&graph, &sides, &costs, 5)? else {
    panic!("the graph has a perfect matching");
};
let found_costs: Vec<i64> = found.iter().map(|assignment| assignment.cost).collect();
assert_eq!(found_costs, [3, 6, 6]);
assert_eq!(found[0].edges, [EdgeId::new(0), EdgeId::new(2)]);

let instance = Instance::new(&graph, &sides, &costs)?;
let claimed: Vec<Vec<EdgeId>> = found.into_iter().map(|assignment| assignment.edges).collect();
assert_eq!(instance.check_k_best(&claimed), Ok(found_costs));
```

## Python

`campion.graph.k_best_assignments` takes the graph, sides and costs of
[`minimum_assignment`](graph-assignment.md#python), which also says how they are read,
and k:

```python
from campion import graph

bipartite = graph.Graph(4, [0, 0, 1, 0, 1], [2, 2, 3, 3, 2])

found = graph.k_best_assignments(bipartite, [False, False, True, True], [1, 4, 2, 3, 3], 5)
print([(assignment.cost, assignment.edges.tolist()) for assignment in found])
```

```text
[(3, [0, 2]), (6, [1, 2]), (6, [3, 4])]
```

A feasible result is a list of `CostedAssignment`, in the order Rust lists them, each with
the read-only `int64` array `edges` and the `int` or `float` `cost` of Rust's. The
partition queue stays inside the solve. An infeasible result is a `HallViolator`, as for
`minimum_assignment`. It refuses what that function refuses, and a negative k raises
`ValueError`. Python has no checker, so to check a list, use `Instance::check_k_best`.

## C++

`k_best_assignments` takes a `Graph`, `is_right`, a cost per edge and `k`, as
[`minimum_assignment`](graph-assignment.md#c) takes the first three, refuses with the
same `AssignmentError` values, and returns an `Int64KBestAssignments` for an `int64_t`
span or a `Float64KBestAssignments` for a `double` span. Its `status()` is an
`AssignmentStatus`. After `Optimal`, assignment `i` costs `costs()[i]` and has the edges
`edges()[offsets()[i]]` up to, but not including, `edges()[offsets()[i + 1]]`, in
ascending id order. After `Infeasible`, the list is empty and `violator()` holds Rust's
violator. This is the instance of the Rust example:

```cpp
#include <campion/graph/Graph.hpp>
#include <campion/graph/Int64KBestAssignments.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

const std::array<uint32_t, 5> sources{0, 0, 1, 0, 1};
const std::array<uint32_t, 5> targets{2, 2, 3, 3, 2};
const std::array<bool, 4> is_right{false, false, true, true};
const std::array<int64_t, 5> costs{1, 4, 2, 3, 3};

auto bipartite = graph::Graph::create(4, sources, targets).ok().value();
auto found = graph::k_best_assignments(*bipartite, is_right, costs, 5).ok().value();
// found->costs() holds 3, 6 and 6, found->offsets() 0, 2, 4 and 6, and
// found->edges() 0, 2, 1, 2, 3 and 4.
```

## Measured results

`benchmarks/graph-k-best-assignment.toml` holds three generated bipartite graphs with
uniform costs from 0 to 1,000,000, of 8 × 8, 110 × 100 and 300 × 300 nodes, and a geometric
300 × 300 graph whose costs are distances between random points. Each forced-pair
computation is far dearer than a solve, so these graphs are much smaller than those of the
other assignment manifests. Every known value is a regression value, because the sum of
the ten costs is a summary. The 8 × 8 value comes from the oracle, and the others are the
solver's checked results. The
manifest's test confirms each recorded list with the checker, its first cost with the
least-cost solver, and the first entry with the oracle. `just crosscheck` compares each
first cost with SciPy's `min_weight_full_bipartite_matching`. On the 8 × 8 entry it also
enumerates every assignment in Python, parallel edges apart, and compares the whole list of
ten costs with the ten least, so a missing or extra assignment shows as a mismatch. The
larger entries are too large to enumerate, so their later costs rest on the checker and the
oracle comparisons of the tests.

The figures below come from that manifest, which has a 60-second time limit. They were
measured at commit `e87f4d8e` on an Apple M1 Max with 10 logical cores and 64 GiB of
memory, running macOS, while other work kept the load average at about 550. The time is
that of the solve alone, from one run of each instance, and covers all ten assignments.
To reproduce them, run this from a clean checkout. The output is evidence, so it is not
committed.

```sh
just bench benchmarks/graph-k-best-assignment.toml > target/graph-k-best-assignment.jsonl
```

| Instance | Left × right | Edges | Sum of ten costs | Microseconds |
|---|---:|---:|---:|---:|
| `k-best-8-1.dimacs` | 8 × 8 | 30 | 31205958 | 158.750 |
| `k-best-110-1.dimacs` | 110 × 100 | 1,200 | 129614731 | 11,280.208 |
| `k-best-300-1.dimacs` | 300 × 300 | 4,200 | 360048758 | 381,357.209 |
| `k-best-geometric-300-1.dimacs` | 300 × 300 | 4,200 | 625964246 | 492,842.375 |

All four runs finished with an optimal outcome and no contradiction.

## References

- K. G. Murty, An algorithm for ranking all the assignments in order of increasing cost,
  Operations Research 16(3), 1968.
- M. L. Miller, H. S. Stone and I. J. Cox, Optimizing Murty's ranked assignment method,
  IEEE Transactions on Aerospace and Electronic Systems 33(3), 1997.
- D. F. Crouse, On implementing 2D rectangular assignment algorithms, IEEE Transactions on
  Aerospace and Electronic Systems 52(4), 2016, for the shortest augmenting path search
  that solves each subproblem.
