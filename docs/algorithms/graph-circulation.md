# Feasible circulations and b-flows

Maturity: preview. The module is `campion_graph::circulation`, reached through the
facade as `campion::graph::circulation`, and its id in run records is
`graph.circulation`. Python reaches it as `campion.graph.feasible_circulation`, and C++ as
`campion::graph::feasible_circulation`.

## What it does

A b-flow on a directed graph sends flow along each arc, at least the arc's lower bound
and at most its upper bound, so that each node's outflow minus its inflow is its supply:
positive where it sends and negative where it demands. With every supply zero it is a
circulation. Shipping plans with minimum loads, schedules with minimum staffing per
shift, and the first phase of a minimum-cost flow ask whether one exists at all.

`circulation::Instance::new` takes a `Digraph`, a supply per node, and a lower and an
upper bound per edge, where an upper bound of `i64::MAX` is infinite. It refuses its input
with `CirculationError`: `SupplyCount` and `BoundCount` for the wrong number of values,
`InvalidBounds` for a lower bound that is negative, infinite or above its upper bound,
`Overflow` for totals out of range, `Unbalanced` for supplies that do not sum to zero, and
`TooLarge` for a graph that leaves no room for the two nodes and an arc per node that the
solve adds. `circulation::solve` returns a `CirculationOutcome`:

- `Feasible { flows }`: a flow per edge that meets every bound and every supply.
- `Infeasible { barrier }`: a barrier, the nodes of a set in ascending order, that proves
  that no flow exists. Its requirement, the negative of its total supply, exceeds what
  the arcs entering it can bring in, net of what the arcs leaving it must take out.

Parallel edges stay distinct. A self-loop carries any flow within its bounds without
changing its node's balance, so the solve gives it its lower bound.

The algorithm is one maximum flow, as LEMON's `Circulation` decides the same question.
Each edge first carries its lower bound, which leaves it room for its upper bound minus
its lower bound and leaves each node an excess: its supply, minus the lower bounds
leaving it, plus those entering it. A super source sends each node of positive excess
that much, and each node of negative excess sends that much on to a super sink. The Dinic
workspace of `campion_graph::flow` finds a maximum flow of that network in O(n²m) time
for n nodes and m edges. If it saturates the super source, the lower bounds plus its flow
on the original edges meet every bound and supply. Otherwise the nodes outside the
minimum cut closest to the super source are the barrier, because that cut's value is
below the total positive excess. It runs to completion, so a time limit does not stop it
and the runner refuses a node limit.

With T the magnitudes of the supplies, plus twice the lower bounds, plus the finite upper
bounds, 4T must stay below `i64::MAX`, the largest accepted total being 2⁶¹ − 1. That
covers the maximum flow's own range rule and every sum of the solve and the checks, so
no sum saturates.

Permuting the edges can change which flow or barrier it returns, but never whether a
flow exists.

## Re-solving after bounds change

`circulation::CirculationWorkspace` is a Rust building block for a constraint solver
that propagates a global cardinality constraint on Régin's flow model. It has no command,
registry entry or binding. `CirculationWorkspace::new` takes an `Instance`, and each
`solve(upper_bounds)` replaces the upper bounds and returns `CirculationStatus::Feasible`
or `Infeasible`. Lower bounds and supplies stay fixed. The solve lowers every flow above
its new upper bound to it and repairs the surplus and deficit this leaves with one
maximum flow on a network built once, holding a forward and a reversed copy of each edge.
Every capacity comes from the flows and the current bounds on each solve, so bounds that
rise again after a backtrack are handled like any others. A failed repair leaves a
barrier that `check_barrier` accepts on `workspace.instance()`, which holds the current
bounds. If the repair's capacities would break the maximum flow's range rule, the solve
starts again from the lower bounds. Once warm, a solve allocates nothing.

After a feasible solve, `residual_labels` gives each node's strongly connected component
in the residual graph. For an edge with lower bound below upper bound and flow at one of
them, `can_leave_bound` says whether some feasible flow moves it off that bound, which is
exactly when its two ends share a component. Edges with equal bounds, and edges whose
flow lies strictly between their bounds, get `None`, because components do not decide
those: with zero supplies, u→v in [0, 2] and v→u in [1, 1] fix both flows at 1, yet the
residual graph runs both ways between u and v. For an edge that cannot leave its bound,
`separating_set` fills a caller's buffer with the nodes its tail reaches at the upper
bound, or its head at the lower bound. That set holds that end and not the other, and
no residual arc leaves it, which is what an explanation needs.

Tests compare every re-solve with `solve` from scratch on random sequences of lowered
bounds and rollbacks, compare the reports with every integer feasible flow of tiny
networks, and compare the components with a search of the residual graph built
explicitly. On a global cardinality constraint of 30 variables with 6 of 10 values each,
closing the arc in use of 20 variables in turn took 20 augmentations and 21,168 arc
scans in all, against 600 and 49,409 for solves from scratch.

## Checking a result

`Instance::check_flow` confirms that a flow has a value per edge, each within its bounds
and finite, and that each node's outflow minus its inflow is its supply.
`Instance::check_barrier` confirms Hoffman's condition: the barrier holds known nodes,
none twice, no arc of infinite upper bound enters it, and its requirement exceeds the
upper bounds of the arcs entering it minus the lower bounds of the arcs leaving it. A
flow brings into the set at most the first and takes out at least the second, so no flow
can meet the requirement, and Hoffman's theorem says that such a set exists whenever no
flow does. Both checks read the instance alone, share nothing with the solve and take
O(n + m) time. They reject a claim with `circulation::Violation`, which names the edge or
node at fault, or the requirement and the capacity of a set that is no barrier.

## The oracle

`campion_graph::brute_force::has_feasible_flow` tries every integer flow per edge from its
lower bound up to its upper bound, capped at the lower bound plus the magnitudes of the
supplies and the lower bounds, which every edge of some feasible flow keeps within when
one exists. Above `MAX_CIRCULATION_FLOWS`, which is 2²⁰ flows, it returns
`TooManyFlows` without searching. Tests compare the solver with it on small random
networks whose arcs have any ends, so self-loops and parallel arcs are common, one arc in
six has no upper bound, and both answers are common. A property test also shows that
permuting the edges leaves feasibility unchanged.

## Command line

```sh
cargo run --release -p campion-cli -- graph circulation crates/campion-graph/tests/fixtures/tiny-min.dimacs
```

```text
status: Feasible
summary: 0
assignment: 1 1 0 2
```

`campion graph circulation` reads a DIMACS `p min` file, which may be compressed as `.gz`,
`.xz` or `.zst`, through the `p min` reader of `campion_graph::formats::min`, and ignores
its costs. The file needs an extension, but any extension will do. An upper bound of
`9223372036854775807`, which is `i64::MAX`, is infinite. Supplies that do not sum to zero
are an error:

```text
error: cannot read unbalanced.dimacs: the supplies sum to 1, not zero
```

The `summary` line is 0 for a feasible flow, because different feasible flows have different
totals. The `assignment` line gives the flow on each arc, in the file's order. Here node 1
sends 3 units to node 3: 1 by way of node 2, which that arc's lower bound asks for, and 2
along the second of two parallel arcs.

An instance without a feasible flow prints `status: Infeasible` and exits with code 3. The
run record has no place for the barrier, which the library returns. `--json` prints the
run record instead of the summary, and `--help` lists the exit codes. A file that cannot
be read, or that the instance refuses, prints an error and exits with code 1.
`statistics.nodes` is zero, because it does not search.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`graph` feature.

```rust
use campion_graph::circulation::{CirculationOutcome, Instance, solve};
use campion_graph::{Digraph, NodeId};

// Node 0 sends 3 to node 2, along an arc that takes 2 at most and one through node 1
// that must carry at least 1.
let graph = Digraph::from_edges(3, &[0, 0, 1], &[2, 1, 2])?;
let instance = Instance::new(graph.clone(), vec![3, 0, -3], vec![0, 1, 1], vec![2, 5, 5])?;
let CirculationOutcome::Feasible { flows } = solve(&instance) else {
    panic!("2 on the direct arc and 1 through node 1 meet every bound");
};
assert_eq!(instance.check_flow(&flows), Ok(()));

// If the path through node 1 takes 0 at most, node 2 cannot receive 3.
let instance = Instance::new(graph, vec![3, 0, -3], vec![0, 0, 0], vec![2, 0, 5])?;
let CirculationOutcome::Infeasible { barrier } = solve(&instance) else {
    panic!("only 2 can reach node 2");
};
assert_eq!(instance.check_barrier(&barrier), Ok(()));
```

## Python

`campion.graph.feasible_circulation` takes a `Digraph`, a supply per node, a capacity per
edge and, optionally, a lower bound per edge, in the order of `campion.flow.ssp` without
the costs. This is the instance of the Rust example:

```python
from campion import graph

digraph = graph.Digraph(3, [0, 0, 1], [2, 1, 2])

flows = graph.feasible_circulation(digraph, [3, 0, -3], [2, 5, 5], [0, 1, 1])
print(flows)

barrier = graph.feasible_circulation(digraph, [3, 0, -3], [2, 0, 5])
print(barrier.nodes)
```

```text
[2 1 1]
[1 2]
```

Supplies, capacities and lower bounds are `int64`, and nothing is cast implicitly, so
another dtype raises `TypeError`. A list becomes the array NumPy gives it. Lower bounds of
`None` are all zero, and a capacity of `graph.INF` is infinite. A feasible result is the
flow per edge as a read-only `int64` array. An infeasible one is a `HoffmanBarrier`, whose
`nodes` are the barrier's nodes in ascending order as a read-only `int64` array. Both
match Rust's exactly. Python has no checker, so to check a result, use Rust's
`check_flow` or `check_barrier`.

Everything that Rust refuses raises `ValueError`: the wrong number of supplies or bounds,
an invalid lower bound, supplies that do not sum to zero, or totals past the
[range](#what-it-does). An array that is not one-dimensional does too. A `Graph` raises
`TypeError`. The solve releases the GIL and runs to completion.

## C++

`campion::graph::feasible_circulation` takes a `Digraph` and spans of a supply per node,
a capacity per edge and a lower bound per edge, in the order of `campion::flow::ssp`
without the costs. This is the instance of the Rust example:

```cpp
#include <campion/graph/CirculationOutcome.hpp>
#include <campion/graph/Digraph.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

const std::array<uint32_t, 3> sources{0, 0, 1};
const std::array<uint32_t, 3> targets{2, 1, 2};
const std::array<int64_t, 3> supplies{3, 0, -3};

auto digraph = graph::Digraph::create(3, sources, targets).ok().value();
const std::array<int64_t, 3> capacities{2, 5, 5};
const std::array<int64_t, 3> lower_bounds{0, 1, 1};
auto found = graph::feasible_circulation(*digraph, supplies, capacities, lower_bounds).ok().value();
// found->status() is CirculationStatus::Feasible, and found->flows() holds 2, 1 and 1.

const std::array<int64_t, 3> narrow{2, 0, 5};
const std::array<int64_t, 3> zeros{0, 0, 0};
auto barrier = graph::feasible_circulation(*digraph, supplies, narrow, zeros).ok().value();
// barrier->status() is CirculationStatus::Infeasible, and barrier->barrier() holds 1 and 2.
```

Supplies, capacities and lower bounds are `int64_t`, and a capacity of `graph::INF` is
infinite. The solve has no workspace, as in Rust, so it returns an opaque
`CirculationOutcome` that owns its arrays. After `Feasible`, `flows()` holds the flow per
edge and `barrier()` is empty. After `Infeasible`, `barrier()` holds the barrier's nodes
in ascending order as `uint32_t` and `flows()` is empty. Both match Rust's exactly, and the
spans stay valid while the outcome lives. C++ has no checker, so to check a result, use
Rust's `check_flow` or `check_barrier`. No call keeps a span, and the digraph is copied.

Each refusal is a `CirculationError` result rather than an exception, checked in this
order:

- `SupplyCount`: the supply span does not have one supply per node.
- `BoundCount`: the capacity or lower bound span does not have one value per edge.
- `TooLarge`: the graph is too large to add the super source, the super sink and an arc
  per node.
- `InvalidBounds`: a lower bound is negative, `INF` or above its capacity.
- `Overflow`: the totals are past the [range](#what-it-does).
- `Unbalanced`: the supplies do not sum to zero.
- `Panic`: Campion panicked, which is a bug.

The solve runs to completion.

## Measured results

`benchmarks/graph-circulation.toml` holds three instances in `p min` files with every cost
zero, of 4 nodes and 3 arcs, 2,000 nodes and 8,000 arcs, and 20,000 nodes and 80,000 arcs,
from `campion_graph::generators::planted_circulation`: a `directed_gnm` digraph with a
planted flow of 0 to 100 per arc, a lower bound at or below it, an upper bound up to 100
above it or, on one arc in eight, none, and the supplies that the flow leaves. A feasible
flow records cost 0, a summary, and an infeasible instance records infeasible, which the
benchmark's regression value 0 treats as a change, so every instance is feasible. The oracle
confirms the first one, and the manifest test checks the solver's flow on each.

The figures below come from `benchmarks/graph-circulation.toml`, which has a 60-second time
limit. They were measured at commit `efe2ecd0` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is
evidence, so it is not committed.

```sh
just bench benchmarks/graph-circulation.toml > target/graph-circulation.jsonl
```

| Instance | Nodes | Arcs | Cost | Microseconds |
|---|---:|---:|---:|---:|
| `planted-circulation-4-3-1` | 4 | 3 | 0 | 65.625 |
| `planted-circulation-2000-8000-1` | 2,000 | 8,000 | 0 | 1,831.709 |
| `planted-circulation-20000-80000-1` | 20,000 | 80,000 | 0 | 36,780.500 |

All three runs found a feasible flow, with no contradiction.

## References

- A. J. Hoffman, Some recent applications of the theory of linear inequalities to
  extremal combinatorial analysis, Proceedings of Symposia in Applied Mathematics 10,
  1960.
- LEMON, the Library for Efficient Modeling and Optimization in Networks: the
  `Circulation` class template, <https://lemon.cs.elte.hu>.
- DIMACS, Network flows and matching: the minimum-cost flow format, first DIMACS
  implementation challenge, 1991.
