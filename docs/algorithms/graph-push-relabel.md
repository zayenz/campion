# Push-relabel maximum flow

Maturity: preview. The function is `campion_graph::flow::push_relabel`, reached
through the facade as `campion::graph::flow::push_relabel`, and its id in run records is
`graph.push_relabel`. Python reaches it as `campion.graph.maximum_flow` with
`algorithm="push_relabel"` or `"push_relabel_fifo"`, and C++ as the `maximum_flow` of
`campion::graph::Int64FlowWorkspace` and `Float64FlowWorkspace` with
`FlowAlgorithm::PushRelabel` or `PushRelabelFifo`.

## What it does

It solves the problem that [Dinic](graph-dinic.md) solves, on the same input and with the
same output: a maximum flow from a source node to a sink node, with the minimum s-t cuts
closest to each terminal. It takes the same `flow::Instance`, on a `Digraph` or a `Graph`,
and returns the same `FlowOutcome`, so every rule of Dinic's page holds here too: directed
and undirected edges, self-loops, parallel edges, zero capacities, the range and its
errors, and the meaning of uniqueness.

`flow::push_relabel(&instance, selection)` is the one-line solve, and
`flow::PushRelabelWorkspace` is the same solve for a caller that repeats it. Once a solve
has warmed it up, it allocates nothing for a network with no more nodes and no more edges
than it has seen, whichever the selection. On `i64` the value, both closest cuts and
`is_cut_unique` equal Dinic's. Only the flows can differ, when the maximum flow is not
unique, and `phases`, which counts global relabellings here rather than blocking flows.
Any `Cost` type serves.

## Selection rules and heuristics

Each node has a label, a lower bound on its distance to the sink along arcs with residual
capacity. A node with excess pushes it along such arcs to nodes one label lower, or else
raises its label to one more than the lowest it has such an arc to. A node at the top
label, the node count, takes no part. `flow::Selection` chooses which node with excess
goes next:

- `HighestLabel`, the default, takes the node with the highest label, as Cherkassky and
  Goldberg's hi_pr does. It runs in O(n²√m) time for n nodes and m edges.
- `Fifo` takes the nodes in the order they gained excess, in O(n³) time.

Both use hi_pr's heuristics:

- The gap heuristic: when a relabelling leaves no node at some label, no node above it can
  reach the sink, so all of them move to the top label at once.
- Global relabelling: a breadth-first search from the sink along open arcs sets every label
  to the exact distance. It starts the search and recurs whenever the relabellings since
  the last one have done more work than 12n + 2m, counting 12 per relabelling plus the arcs
  it scans, which is hi_pr's frequency.

The solve has two phases, as in hi_pr. The first builds a preflow, in which a node may hold
more than it sends on. It ends when no node below the top label holds excess, and the
excess at the sink is then the value of a minimum cut. The second turns the preflow into a
flow: it returns the excess left at other nodes to the source, first in, first out, along
arcs that only cancel flow, so no edge's flow grows.

## Infinite capacities

Infinite capacities mean what they mean for Dinic, and an instance is infeasible in
exactly the same cases. The excess of a preflow must be finite, though, so the search
handles them in three steps:

1. A breadth-first search from the source along infinite arcs comes first. If it reaches
   the sink, the outcome is `Infeasible`, with a shortest such path, as for Dinic.
   Otherwise the nodes it reaches, the source set, lie on the source side of every cut
   without an infinite edge, so they act as one source: they stay at the top label, and
   the first phase begins by saturating the finite arcs that leave them.
2. Every other infinite capacity counts as 2T during both phases, where T is the total of
   the finite capacities of edges that are not self-loops. A finite minimum cut is at most
   T, so no cut through such an edge can be minimum. Without this, flow could circle a
   cycle of infinite arcs and leave the range.
3. Last, each node of the source set receives its deficit along the infinite arc by which
   the first search reached it, and the cuts come from the residuals of the true
   capacities.

## Range and `f64`

The range rule is Dinic's: 4T must be finite. The excess that saturating the arcs out of
the source set creates is at most T in all, a flow is at most 2T in magnitude, and a
residual at most 4T, on an undirected edge of infinite capacity. The second phase only
shrinks flows, and the routing through the source set adds at most the flow's value.

On `f64` the search uses no tolerance, and it terminates. A push moves the smaller of an
excess and a residual, and whichever set the amount reaches exact zero, while the other
stays positive. In the second phase rounding can leave excess at a node that no arc can
cancel back towards the source. That node reaches the top label and keeps its excess,
which is dropped from the flow rather than relabelled without end. So on `f64` a flow can
break conservation or a capacity by a little, as Dinic's can, and the checks are advisory
in the same way: they are a proof only when the capacities, the flows and their sums are
integers below 2⁵³.

## Checking a result

The checks are Dinic's, on the same `flow::Instance`, and [Dinic's
page](graph-dinic.md#checking-a-result) describes them. `SolutionChecker` confirms a
feasible flow of the claimed value, `check_cut` proves the flow maximum with either closest
cut, and `check_path` proves an infeasible outcome. The tests compare push-relabel with
Dinic, with both selections, on generated networks with parallel edges, self-loops, zero
and infinite capacities, and require both of these checks to accept every result.

## Command line

```sh
cargo run --release -p campion-cli -- graph max-flow crates/campion-graph/tests/fixtures/flow-max.dimacs --algorithm push-relabel
```

```text
status: Optimal
cost: 5
assignment: 3 2 1 2 3
```

`campion graph max-flow` runs Dinic unless `--algorithm push-relabel` asks for this
solver, and it reads the same DIMACS `p max` files, prints the same summary and exits with
the same codes, as [Dinic's page](graph-dinic.md#command-line) describes. `--fifo` selects
first in, first out instead of highest label first, and without `--algorithm push-relabel`
it is a usage error, exit code 2. The run record's solver configuration holds the
selection, as `mode`, which is `highest_label` or `fifo`.

## Rust

The crate is not published yet, so depend on it by path, or on the facade.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_graph::flow::{FlowOutcome, Instance, Selection, push_relabel};
use campion_graph::{Digraph, NodeId};

let graph = Digraph::from_edges(4, &[0, 0, 1, 1, 2], &[1, 2, 2, 3, 3])?;
let capacities = [3, 2, 1, 2, 3];
let instance = Instance::directed(&graph, &capacities, NodeId::new(0), NodeId::new(3))?;

let FlowOutcome::Optimal(found) = push_relabel(&instance, Selection::HighestLabel) else {
    panic!("every capacity is finite");
};
assert_eq!(found.value, 5);
assert_eq!(instance.check_cut(&found.flows, &found.closest_to_source), Ok(()));

let claimed = Solution::new(found.flows, found.value).unwrap();
assert_eq!(instance.check(&claimed), Ok(()));
```

## Python

`campion.graph.maximum_flow` runs Dinic unless `algorithm` asks for push-relabel:
`"push_relabel"` takes the node with the highest label first and `"push_relabel_fifo"`
takes nodes first in, first out, as the command line's `--fifo` does. This is the
instance of the Rust example:

```python
from campion import graph

network = graph.Digraph(4, [0, 0, 1, 1, 2], [1, 2, 2, 3, 3])

for algorithm in ["push_relabel", "push_relabel_fifo"]:
    found = graph.maximum_flow(network, [3, 2, 1, 2, 3], 0, 3, algorithm)
    print(found.value, found.flows, found.closest_to_source)
```

```text
5 [3 2 1 2 3] [ True False False False]
5 [3 2 1 2 3] [ True False False False]
```

The arguments, results and errors are those of Dinic, which
[its page](graph-dinic.md#python) describes, and they match Rust's `push_relabel`
exactly. `phases` counts the global relabellings, and an unknown algorithm raises
`ValueError`.

## C++

A flow workspace's `maximum_flow` runs Dinic unless its last argument, a
`FlowAlgorithm`, asks for push-relabel: `PushRelabel` takes the node with the highest
label first and `PushRelabelFifo` takes nodes first in, first out, as the command line's
`--fifo` does. This is the instance of the Rust example:

```cpp
#include <campion/graph/Digraph.hpp>
#include <campion/graph/FlowAlgorithm.hpp>
#include <campion/graph/Int64FlowWorkspace.hpp>

namespace graph = campion::graph;

const std::array<uint32_t, 5> sources{0, 0, 1, 1, 2};
const std::array<uint32_t, 5> targets{1, 2, 2, 3, 3};
const std::array<int64_t, 5> capacities{3, 2, 1, 2, 3};

auto network = graph::Digraph::create(4, sources, targets).ok().value();
auto workspace = graph::Int64FlowWorkspace::create();
auto status =
    workspace->maximum_flow(*network, capacities, 0, 3, graph::FlowAlgorithm::PushRelabelFifo).ok().value();
// status is FlowStatus::Optimal, workspace->value() is 5, and
// workspace->closest_to_source() holds true, false, false and false.
```

The workspace is the opaque handle of Dinic's, which [its page](graph-dinic.md#c) describes,
with the same results and errors, and they match Rust's `push_relabel` exactly. It keeps
the buffers of Dinic and of push-relabel apart, so a caller can switch between the
algorithms and each stays warm, and its results are those of the last solve. `phases()`
counts the global relabellings after a push-relabel solve.

## Measured results

`benchmarks/graph-push-relabel.toml` holds the three generated grid networks of
`benchmarks/graph-dinic.toml`, of 4 × 4, 30 × 30 and 100 × 100 nodes with capacities from 1
to 1000, under their own names, so the two solvers can be compared instance by instance.
The manifest measures highest-label selection, the default. The first optimum comes from
the oracle and the other two from Dinic's checked results, which push-relabel must match.
The manifest's test solves each entry again and checks both closest cuts, and for the two
larger entries it asserts more than one global relabelling.

The figures below come from `benchmarks/graph-push-relabel.toml`, which has a 60-second time
limit. They were measured at commit `efe2ecd0` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is
evidence, so it is not committed.

```sh
just bench benchmarks/graph-push-relabel.toml > target/graph-push-relabel.jsonl
```

| Instance | Nodes | Flow value | Microseconds |
|---|---:|---:|---:|
| `push-relabel-4x4-1` | 16 | 1,281 | 102.500 |
| `push-relabel-30x30-1` | 900 | 9,004 | 483.958 |
| `push-relabel-100x100-1` | 10,000 | 29,706 | 12,471.792 |

All three runs finished with an optimal outcome and no contradiction.

## References

- A. V. Goldberg and R. E. Tarjan, A new approach to the maximum-flow problem, Journal of
  the ACM 35(4), 1988.
- B. V. Cherkassky and A. V. Goldberg, On implementing the push-relabel method for the
  maximum flow problem, Algorithmica 19, 1997. Its hi_pr program is the model here: the
  design is followed, and no code is ported.
- The comparison of maximum flow implementations in arXiv 1507.01926, which found hi_pr
  clearly ahead on DIMACS instances.
