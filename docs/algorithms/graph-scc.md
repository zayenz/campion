# Strongly connected components

Maturity: preview. The module is `campion_graph::scc`, reached through the facade as
`campion::graph::scc`, and its id in run records is `graph.scc`. Python reaches it as
`campion.graph.strongly_connected_components`, `topological_order` and `condensation`,
and C++ as `campion::graph::SccWorkspace` and `campion::graph::condensation`.

## What it does

Two nodes share a strongly connected component when each reaches the other along
edges. Every node of a `Digraph` is in exactly one component, and a node on no cycle is
a component of its own.

- `scc::strongly_connected_components` returns `StrongComponents`: the `count` and one
  label per node.
- `scc::topological_order` returns the nodes in an order that runs every edge forward,
  or a `Cycle` that shows no such order exists.
- `scc::condensation` contracts each component to a node. Its `graph` has no cycle, its
  `input_edges` give the input edge behind each of its edges, and its `labels` give each
  input node's component.
- `scc::SccWorkspace` gives the first two answers for a caller that repeats a solve.

The algorithm is Tarjan's, in O(n + m) time for n nodes and m edges. It keeps explicit
frames and does not recurse, so a path of a million nodes needs no more of the thread's
stack than a path of ten. A cycle is found by a walk inside the first component of two
or more nodes, which ends when it repeats a node.

## Numbering

Components are numbered from zero in a topological order of the condensation: an edge
between two components runs from the lower number to the higher. So labels never fall
along an edge, and a condensation's edges all run up its node ids.

The search tries nodes in ascending id order and each node's arcs in `out_arcs` order,
which sorts by head. The labels therefore depend only on which edges exist, and
permuting the input edges changes neither the labels, the count nor a topological
order. A `Cycle` can differ among parallel edges, because it takes the lowest arc id.

## Self-loops and parallel edges

A self-loop is inert, as everywhere in `campion-graph`. It joins nothing and it is not a
`Cycle`, so a graph whose only cycles are self-loops has a topological order. If your
problem treats `x before x` as a contradiction, look for self-loops yourself: an edge
with equal ends.

Parallel edges change no component. Each parallel edge between two components stays an
edge of the condensation, so `input_edges` can reach all of them. Deduplicate them if
you need a simple graph.

## Masks and the workspace

`SccWorkspace::solve` takes a whole graph, and `solve_in` takes a `View`, which hides
nodes and edges without changing the graph. A hidden node has no component, so its label
is `None`, and it appears in no result. A hidden edge joins nothing, and an edge with a
hidden end is hidden. `scc::condensation` takes a `View` too, and `View::ALL` shows the
whole graph.

After a solve, `count`, `labels`, `grouped_nodes`, `cycle` and `topological_order` answer
for it until the next solve. Once a workspace has solved a graph, a solve of a graph with
no more nodes allocates nothing, whatever its shape, because the search's stacks take
room for every node up front. That holds with masks, and when the graph has a cycle.

`solve_in` refuses a view that does not have one flag per node or per edge with
`ViewError`, and leaves the last solve's results in place. Nothing else here can fail:
components always exist, an empty graph has none, and the algorithm runs to completion,
so a time limit does not stop it and the runner refuses a node limit.

## Checking a result

`scc::Instance` borrows a whole `Digraph` and implements
`campion_core::SolutionChecker`, with a label per node as the assignment and the
component count as the cost. It reads the graph and shares nothing with the search, and
it proves a labelling correct in O(n + m):

- If each label's nodes reach each other without leaving the label, no two components
  share a label.
- If labels never fall along an edge, they stay equal around any cycle, so no component
  is split across labels.

The proof rests on that second condition, so the checker accepts any numbering from zero
up in which labels never fall, and refuses a correct partition numbered otherwise. It
rejects a claim with `scc::Violation`.

`Instance::check_topological_order` confirms that an order holds every node once and runs
every edge but a self-loop forward. `Instance::check_cycle` confirms that arcs are the
forward arcs of a closed walk of at least two edges with no repeated node. One of the
two always succeeds on what `scc::topological_order` returns, and each rules out the
other answer.

The checker has no form for a masked result. Tests check those against a graph rebuilt
from what the masks show.

## The oracle

`campion_graph::brute_force::strong_components` closes the reachability relation by
Warshall's algorithm and gives two nodes one label exactly when each reaches the other.
Its labels count from zero in order of each component's smallest node, so compare
partitions with it and not numbers. Above `MAX_REACHABILITY_NODES`, which is 64 nodes, it
returns `TooManyReachabilityNodes` without searching.

## Command line

```sh
cargo run --release -p campion-cli -- graph scc crates/campion-graph/tests/fixtures/tiny-sp.dimacs
```

```text
status: Feasible
summary: 2
assignment: 1 1 0
```

`campion graph scc` reads a DIMACS `p sp` file, which may be compressed as `.gz`, `.xz`
or `.zst`, and ignores each arc's weight, so an infinite weight is an arc like any other.
The file needs an extension, but any extension will do. The `summary` line is the number of
components, a summary, because the problem has no objective. The `assignment` line gives
each node's component. Here nodes 0 and 1 are on a cycle, and node 2 has only a
self-loop.

`--json` prints the run record instead of the summary, and `--help` lists the exit
codes. An instance that cannot be read prints an error and exits with code 1. The cost
is a summary, so the status is always feasible, never optimal or infeasible, and the
record has no bound. `statistics.nodes` is zero, because it does not search. The run record has no place for an order or a cycle, which the library
returns.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`graph` feature.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_graph::scc::{Instance, condensation, strongly_connected_components, topological_order};
use campion_graph::{Digraph, View};

// Nodes 1 and 2 form a cycle, entered from node 0.
let graph = Digraph::from_edges(3, &[0, 1, 2], &[1, 2, 1])?;

let components = strongly_connected_components(&graph);
assert_eq!(components.labels, [0, 1, 1]);

let claimed = Solution::new(components.labels, i64::from(components.count)).unwrap();
let instance = Instance::new(&graph);
assert_eq!(instance.check(&claimed), Ok(()));

let cycle = topological_order(&graph).unwrap_err();
assert_eq!(instance.check_cycle(&cycle.arcs), Ok(()));

let contracted = condensation(&graph, View::ALL)?;
assert_eq!(contracted.graph.edge_count(), 1);
```

## Python

`campion.graph` builds a `Digraph` from a node count and two arrays of edge ends, and
three functions give the three answers of the Rust functions. This is the instance of the
Rust example:

```python
from campion import graph

# Nodes 1 and 2 form a cycle, entered from node 0.
digraph = graph.Digraph(3, [0, 1, 2], [1, 2, 1])

components = graph.strongly_connected_components(digraph)
print(components.count, components.labels)

cycle = graph.topological_order(digraph)
print(cycle.arcs)

contracted = graph.condensation(digraph)
print(contracted.graph.edge_count, contracted.input_edges)

print(graph.topological_order(graph.Digraph(3, [2, 0], [0, 1])))
```

```text
2 [0 1 1]
[2 4]
1 [0]
[2 0 1]
```

The ends may be NumPy arrays of any integer dtype or lists of integers, and ids count
from zero.

`strongly_connected_components` returns a `StrongComponents`, whose `count` is an `int`
and whose `labels` are a read-only `int64` array, numbered as [Numbering](#numbering)
says. `topological_order` returns the order as a read-only `int64` array of node ids, or a
`Cycle`, whose `arcs` are a read-only `int64` array: arc `2e` runs along edge `e` from its
source to its target. `condensation` contracts the whole graph and returns a
`Condensation`, whose `graph` is a `Digraph` and whose `input_edges` and `labels` are
read-only `int64` arrays. Python has no masks, so every node has a label. The results
match Rust's exactly. Python has no checker, so to check a result, use the Rust one.

Everything that Rust refuses raises `ValueError`: an unknown node in the graph or ends
that do not pair up. A node id outside 32 bits and an array that is not one-dimensional do
too. A `Graph` raises `TypeError`. The solves release the GIL and run to completion, so
Ctrl-C has no effect until they return. Python has no workspace.

## C++

`campion/graph` builds a `Digraph` from a node count and two spans of edge ends. An
`SccWorkspace` solves it, and `condensation` contracts it. This is the instance of the
Rust example:

```cpp
#include <campion/graph/Condensation.hpp>
#include <campion/graph/Digraph.hpp>
#include <campion/graph/SccWorkspace.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

// Nodes 1 and 2 form a cycle, entered from node 0.
const std::array<uint32_t, 3> sources{0, 1, 2};
const std::array<uint32_t, 3> targets{1, 2, 1};

auto digraph = graph::Digraph::create(3, sources, targets).ok().value();
auto workspace = graph::SccWorkspace::create();
workspace->solve(*digraph);
// workspace->count() is 2, workspace->labels() holds 0, 1 and 1,
// workspace->cycle() holds arcs 2 and 4, and workspace->topological_order()
// is empty.

auto contracted = graph::condensation(*digraph).ok().value();
// contracted->graph().edge_count() is 1, and contracted->input_edges() holds 0.
```

A workspace is an opaque handle that keeps Rust's `SccWorkspace` and its last result, so
a caller can reuse it. Once it has solved a digraph, a solve of a digraph with no more
nodes allocates nothing, whatever its shape, as in Rust.

After a solve, the workspace's `count()`, `labels()`, `grouped_nodes()` and `cycle()` are
Rust's, with every id as a `uint32_t`. C++ has no masks, so every node has a label.
`cycle()` holds arc ids, where arc `2e` runs along edge `e` from its first end to its
second, and is empty when the only cycles are self-loops. `topological_order()` is
`grouped_nodes()` when `cycle()` is empty and empty otherwise, so on a digraph with nodes
an empty order means a cycle. The spans stay valid until the next solve or until the
workspace is destroyed. Before the first solve they are empty and the count is zero.

`condensation` contracts the whole digraph and returns a `Condensation`. Its `graph()` is
a `Digraph` that lives as long as the `Condensation`, and its `input_edges()` and
`labels()` are spans of `uint32_t` ids. The results match Rust's exactly. C++ has no
checker, so to check a result, use the Rust one.

Every digraph has components, so neither call refuses anything. Each returns an error
result only as `SccError::Panic`, when Campion panicked, which is a bug, and a workspace's
results then have no meaning until its next solve. `Digraph::create` refuses its input
with the `GraphError` values that [Kruskal's page](graph-kruskal.md#c) lists. The solves
run to completion.

## Measured results

These figures come from `benchmarks/graph-scc.toml`, which has a 60-second time limit.
They were measured at commit `ebd987ac` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is evidence, so it
is not committed.

```sh
just bench benchmarks/graph-scc.toml > target/graph-scc.jsonl
```

| Instance | Nodes | Edges | Components | Microseconds |
|---|---:|---:|---:|---:|
| `directed-gnm-40-1.dimacs` | 40 | 80 | 17 | 18.125 |
| `directed-gnm-5000-1.dimacs` | 5,000 | 10,000 | 1,785 | 287.916 |
| `directed-gnm-200000-1.dimacs` | 200,000 | 400,000 | 72,940 | 21,074.625 |

All three runs finished with an optimal outcome and no contradiction.

The manifest holds three directed random graphs with two edges per node, which leaves one
giant component and many small ones.

The first entry's count comes from the oracle. The other two are too large for it, so
their known values are regression values, the solver's own results accepted by its
checker.