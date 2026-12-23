# Euler trails and circuits

Maturity: preview. The module is `campion_graph::euler`, reached through the facade
as `campion::graph::euler`, and its id in run records is `graph.euler`. Python reaches it
as `campion.graph.euler_trail`, and C++ as `campion::graph::euler_trail`.

## What it does

An Euler trail is a walk that uses every edge of a graph exactly once, and an Euler
circuit is one that ends where it starts. Drawing a figure without lifting the pen, and
routing a plotter or a snowplough over every street once, ask for one.

`euler::Instance` is `Undirected(Graph)` or `Directed(Digraph)`, and `euler::solve`
returns an `EulerOutcome`:

- `Circuit(arcs)`: a closed trail, whenever one exists.
- `Trail(arcs)`: an open trail, when no circuit exists but a trail does. It starts at an
  odd node of a graph, or at the node of a digraph with one more arc out than in.
- `Obstruction(obstruction)`: an `Obstruction` that proves that no trail exists.
  `Unbalanced(nodes)` lists the unbalanced nodes, whose imbalance adds up to more than
  two: in a graph the nodes of odd degree, more than two of them, and in a digraph the
  nodes whose out-degree and in-degree differ, by more than two in all.
  `Disconnected([a, b])` names two nodes that both have an edge but lie in different
  weakly connected components.

A trail is a sequence of `ArcId`s: arc `2e` traverses edge `e` from its first end to its
second, and arc `2e + 1` back. On a digraph every arc is forward. Parallel edges are
traversed separately, and nodes without edges play no part, so a graph without edges has
the empty circuit.

Self-loops are the exception to the rule of the crate. Elsewhere they are inert, but an
Euler trail must use every edge, so here a self-loop is traversed: it adds two to its
node's degree in a graph, and one to each of its in- and out-degree in a digraph. A node
whose only edge is a self-loop still has an edge, so it must lie in the same component
as the others.

The algorithm is Hierholzer's, in O(n + m) time for n nodes and m edges. It first checks
the degrees, and returns `Unbalanced` if they rule out a trail. Otherwise it walks from
the forced start, or from the first end of edge 0, along unused edges until it is stuck,
and on the way back splices in the closed detours that start at nodes with unused edges.
An explicit stack stands in for recursion, so a trail of millions of edges cannot
overflow the call stack. A walk that leaves an edge unused shows that the edges are not
connected, and `Disconnected` names the start and an end of the first unused edge. It
runs to completion, so a time limit does not stop it and the runner refuses a node limit.

Permuting the edges can change which trail it returns, but never whether a trail exists
or whether it is a circuit.

## Checking a result

`Instance::check_trail` confirms that a trail takes each edge exactly once, along one of
its arcs, forward only on a digraph, and that each arc starts where the one before it
ends. `Instance::check_circuit` also confirms that it ends where it starts.
`Instance::check_obstruction` confirms an obstruction: for `Unbalanced`, that each listed
node is unbalanced, none is listed twice and their imbalance adds up to more than two,
which a trail cannot have, because it enters and leaves every node it passes through
except its two ends; for `Disconnected`, that both nodes have an edge and that no chain of
edges joins them, ignoring direction. The checks count degrees from the edge list and join
components with a `UnionFind`, sharing nothing with the search, and take O(n + m) time.
They reject a claim with `euler::Violation`, which names the position, edge or node at
fault.

## The oracle

`campion_graph::brute_force::has_euler_trail` and `has_euler_circuit` search the orders of
the edges from every start node, remembering the states of used edges and current node
from which no order completes. Above `MAX_EULER_EDGES`, which is 16 edges, they return
`TooManyEulerEdges` without searching. Tests compare the solver with them on small random
graphs and digraphs whose edges have any ends, so self-loops and parallel edges are
common.

## Command line

```sh
cargo run --release -p campion-cli -- graph euler crates/campion-graph/tests/fixtures/two-triangles.dimacs
```

```text
status: Feasible
summary: 7
assignment: 4 0 2 12 6 8 10
```

`campion graph euler` reads a DIMACS `p edge` file as a graph and a `p sp` file as a
digraph, which may be compressed as `.gz`, `.xz` or `.zst`, and ignores their weights. The
file needs an extension, but any extension will do. The `summary` line is the number of edges
in the trail, which is every edge of the file, as a summary, because the problem has no
objective. The `assignment` line gives the trail's arcs in order: arc `2e` traverses edge
`e`, counting the file's edges from zero, from its first end to its second, and arc
`2e + 1` back. Here nodes 3 and 4 of two triangles joined by an edge are odd, so the trail
runs from node 3 round the first triangle, across the joining edge and round the second
triangle to node 4. Whether the trail is a circuit shows in whether it ends where it
starts.

A graph without a trail prints `status: Infeasible` and exits with code 3. The run record
has no place for the obstruction, which the library returns. `--json` prints the run
record instead of the summary, and `--help` lists the exit codes. A file that cannot be
read, or of another DIMACS form, prints an error and exits with code 1.
`statistics.nodes` is zero, because it does not search.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`graph` feature.

```rust
use campion_graph::euler::{EulerOutcome, Instance, solve};
use campion_graph::{Digraph, Graph};

// A triangle with a pendant edge from node 0 to node 3: nodes 0 and 3 are odd.
let graph = Graph::from_edges(4, &[0, 1, 2, 0], &[1, 2, 0, 3])?;
let instance = Instance::Undirected(graph);
let EulerOutcome::Trail(trail) = solve(&instance) else {
    panic!("two odd nodes give an open trail");
};
assert_eq!(trail.len(), 4);
assert_eq!(instance.check_trail(&trail), Ok(()));

// Two arcs out of node 0 and none back leave no trail.
let instance = Instance::Directed(Digraph::from_edges(3, &[0, 0], &[1, 2])?);
let EulerOutcome::Obstruction(obstruction) = solve(&instance) else {
    panic!("node 0 has two more arcs out than in");
};
assert_eq!(instance.check_obstruction(&obstruction), Ok(()));
```

## Python

`campion.graph.euler_trail` takes a `Graph` or a `Digraph`. These are the instances of the
Rust example:

```python
from campion import graph

# A triangle with a pendant edge from node 0 to node 3: nodes 0 and 3 are odd.
trail = graph.euler_trail(graph.Graph(4, [0, 1, 2, 0], [1, 2, 0, 3]))
print(trail.arcs, trail.is_circuit)

# Two arcs out of node 0 and none back leave no trail.
print(graph.euler_trail(graph.Digraph(3, [0, 0], [1, 2])).nodes)
```

```text
[0 2 4 6] False
[0 1 2]
```

A trail or circuit is an `EulerTrail`, whose `arcs` are a read-only `int64` array of the
arc ids, and whose `is_circuit` tells which of the two Rust found. An obstruction is an
`Unbalanced` or a `Disconnected`, after Rust's two kinds, whose `nodes` are a read-only
`int64` array of the listed nodes or the two nodes. The results match Rust's exactly.
Python has no checker, so to check a result, use the Rust ones.

Any other argument raises `TypeError`. The graph is copied for the solve, which releases
the GIL and runs to completion.

## C++

`campion::graph::euler_trail` takes a `Graph` or a `Digraph`. These are the instances of
the Rust example:

```cpp
#include <campion/graph/Digraph.hpp>
#include <campion/graph/EulerStatus.hpp>
#include <campion/graph/EulerTrail.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

// A triangle with a pendant edge from node 0 to node 3: nodes 0 and 3 are odd.
const std::array<uint32_t, 4> sources{0, 1, 2, 0};
const std::array<uint32_t, 4> targets{1, 2, 0, 3};
auto pendant = graph::Graph::create(4, sources, targets).ok().value();
auto trail = graph::euler_trail(*pendant).ok().value();
// trail->status() is EulerStatus::Trail and trail->arcs() holds 0, 2, 4 and 6.

// Two arcs out of node 0 and none back leave no trail.
const std::array<uint32_t, 2> tails{0, 0};
const std::array<uint32_t, 2> heads{1, 2};
auto fork = graph::Digraph::create(3, tails, heads).ok().value();
auto obstruction = graph::euler_trail(*fork).ok().value();
// obstruction->status() is EulerStatus::Unbalanced and obstruction->nodes() holds
// 0, 1 and 2.
```

An `EulerTrail`'s `status()` is `Circuit` or `Trail` for the two kinds of trail Rust
finds, and `Unbalanced` or `Disconnected` for its two kinds of obstruction. `arcs()` is a
span of the trail's `uint32_t` arc ids, empty for an obstruction, and `nodes()` a span of
the obstruction's nodes, empty for a trail. The spans live as long as the result does.
The results match Rust's exactly. C++ has no checker, so to check a result, use the Rust
ones.

The call returns an error result only as `EulerError::Panic`, when Campion panicked,
which is a bug. The graph is copied for the solve, which runs to completion.

## Measured results

These figures come from `benchmarks/graph-euler.toml`, which has a 60-second time
limit. They were measured at commit `eb5f629a` on an Apple M1 Max with 10 logical
cores and 64 GiB of memory, running macOS. The time is that of the solve alone, from one
run of each instance. To reproduce them, run this from a clean checkout. The output is
evidence, so it is not committed.

```sh
just bench benchmarks/graph-euler.toml > target/graph-euler.jsonl
```

| Instance | Nodes | Edges | Trail length | Microseconds |
|---|---:|---:|---:|---:|
| `walk-6-12-open-1.dimacs` | 6 | 12 | 12 | 20 |
| `directed-walk-1000-10000-closed-1.dimacs` | 1,000 | 10,000 | 10,000 | 242 |
| `walk-50000-200000-closed-1.dimacs` | 50,000 | 200,000 | 200,000 | 28,130 |
| `directed-walk-100000-400000-open-1.dimacs` | 100,000 | 400,000 | 400,000 | 62,967 |

All four runs finished with an optimal outcome, matching the known value, and no
contradiction.

`benchmarks/graph-euler.toml` holds two graphs in `p edge` files and two digraphs in
`p sp` files, of 12, 10,000, 200,000 and 400,000 edges, from
`campion_graph::generators::random_walk` and `directed_random_walk`: walks of uniformly
drawn steps from node 0, so their edges in input order are an Euler trail, with self-loops
and parallel edges, and a closed walk returns to node 0. The recorded cost is the edge
count, a summary, and a graph without a trail records infeasible, which the benchmark's
regression value treats as a change, so every instance is a walk. The oracle confirms the first
one, and the manifest test checks the solver's trail on each.

## References

- C. Hierholzer, Über die Möglichkeit, einen Linienzug ohne Wiederholung und ohne
  Unterbrechung zu umfahren, Mathematische Annalen 6, 1873.
- L. Euler, Solutio problematis ad geometriam situs pertinentis, Commentarii academiae
  scientiarum Petropolitanae 8, 1741.
