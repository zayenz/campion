# Edmonds' maximum matching on general graphs

Maturity: preview. The module is `campion_graph::matching`, reached through the facade
as `campion::graph::matching`, and its id in run records is `graph.edmonds`. Python
reaches it as `campion.graph.maximum_matching`, and C++ as
`campion::graph::GeneralMatchingWorkspace`.

## What it does

`matching::maximum_matching` takes any `Graph` and returns a `GeneralMatching`:

- `mates`: per node, the arc leaving it along its matched edge, or `None` if it is
  free.
- `edges`: the matched edges in ascending id order.
- `barrier`: the Gallai-Edmonds set A in ascending id order, which proves the
  matching maximum.

`matching::GeneralMatchingWorkspace` runs the same solve on buffers that it keeps
between calls, for a caller with a solve in its own loop. Once warm, it allocates
nothing for a graph with no more nodes and no more edges than it has already seen.

A two-sided minimum-degree start matches most nodes. Edmonds' algorithm then grows
an alternating tree from each free node that remains. An odd cycle in a tree is a
blossom, which the search treats as one node. A union-find over nodes records each
blossom and its base, so the graph itself never changes, and Gabow's labels recover
the augmenting path through any nesting. The trees grow depth first, so the edge
that closes a blossom always joins a node to its ancestor, and each node first looks
for a free neighbour, which is Kececioglu and Pecqueur's stopping test. A tree that
finds no path keeps its labels, and no later search repeats its work.

This takes O(nm α) time for n nodes and m edges, where α is the inverse Ackermann
function. No step recurses, so neither a long path nor blossoms nested as deep as
the graph can exhaust the stack.

`GeneralMatchingWorkspace::searches` returns how many trees the last solve grew,
one per free node it met, and `GeneralMatchingWorkspace::blossoms` how many blossoms
it closed. The start is strong enough that dense random graphs often need no blossom
at all.

The sources are Edmonds (1965), Gabow (1976), Tarjan (1983) and Kececioglu and
Pecqueur (1998). The `matching` module documentation cites them in full. Nothing is
ported from another code base. The tests copy the blossom shapes of NetworkX's
`test_matching.py`, and note their source.

## Warm start

`GeneralMatchingWorkspace::maximum_from` takes a list of edges and starts from them
instead of the minimum-degree start. It reads the list in order and keeps each edge
that exists, is not a self-loop and shares no node with an edge already kept. It
drops the rest silently, so a stale seed costs time, never correctness. An empty
seed means no start at all.

The result has the same size and the same barrier as a solve from scratch, though
perhaps other edges. A warm workspace allocates nothing here either. The seed cannot
borrow from the workspace, so to continue from the last result, copy `edges()` first.

The solver takes no `View`, unlike Hopcroft-Karp, and has no `repair`.

## Self-loops and parallel edges

- A self-loop is inert. It is never matched, and a seed that names one loses it.
- Parallel edges stay distinct, and a matching uses at most one of them. A mate is
  an arc, so it says which one.
- An isolated node stays free. It is in the set D, so it stays out of the barrier.

The result is a function of the input, so a repeated call returns the same edges.
Edge ids follow input order, so permuting the input can change which of several
maximum matchings comes back. The size stays the same, and so does the barrier,
which depends on the graph alone.

## Errors

None. Any `Graph` is valid input, so `maximum_matching` returns its result directly. An
empty graph and a graph with no edges have an empty matching. The algorithm runs to
completion, so a time limit does not stop it and the runner refuses a node limit. The
outcome through the runner is always optimal, never infeasible. Its `statistics.nodes`
is zero, because it counts no search nodes.

## Checking a result

`matching::Instance` borrows a graph, and it needs no solver. It has two checks that
apply here, and they differ in what they prove.

It implements `campion_core::SolutionChecker`, with a list of edge ids as the
assignment and the matching's size as the cost. This confirms that the edges are a
matching. It does not prove the matching maximum.

`Instance::check_barrier` does prove it, from the edges and a barrier. Remove the
barrier's nodes from the graph and count the components with an odd number of nodes.
A matching leaves a node of each odd component free, unless it joins that component
to a barrier node, and each barrier node can serve only one. With n nodes, that bounds
every matching at (n + barrier size - odd components) / 2 edges, which is the
Tutte-Berge formula. A matching of that size is therefore maximum. The check uses no
labels and no blossom code, only a plain union-find, and a barrier that proves this
exists for every graph, unlike a König cover.

The barrier also recovers the whole Gallai-Edmonds decomposition. The odd components
left by removing it are the set D, the nodes that some maximum matching leaves free.
The even components are the set C, whose nodes every maximum matching pairs among
themselves. The set A is the barrier itself, and it depends only on the graph.

`Instance::in_view` makes both checks against a view: a matching may not use a hidden
edge, and the bound counts only what is visible. A hidden node in a barrier only
loosens the bound, so it proves nothing false.

`matching::Violation` gives the reason for a refusal. `check` also refuses a claim
whose size is wrong.

## The oracle

`campion_graph::brute_force::maximum_matching_size` tries every set of disjoint
edges and returns the size of the largest, on any graph, and tests compare the
solver with it. Above `MAX_EDGES`, which is 24 edges that are not self-loops, it
returns `TooManyEdges` without searching.

## When to use it

Use it for a maximum matching of a graph that may have odd cycles. On a bipartite
graph, use Hopcroft-Karp, whose O(√n m) bound is better. Use
`GeneralMatchingWorkspace` when you solve repeatedly, and the free function otherwise.
Use `maximum_from` when you already hold most of a matching. Use the oracle in tests
and not as a solver.

## Command line

```sh
cargo run --release -p campion-cli -- graph matching crates/campion-graph/tests/fixtures/tiny-blossom.dimacs
```

```text
status: Optimal
cost: 3
assignment: 3 5 6
```

`campion graph matching` reads a DIMACS `p edge` file, which may be compressed as
`.gz`, `.xz` or `.zst`. The file needs an extension, but any extension will do. The
`cost` line gives the matching's size, which is the problem's objective value, and
the problem maximises it. The `assignment` line lists the matched edges' ids, which
count from zero in file order.

An edge whose cost is `9223372036854775807` is infinite, so it is absent. Other costs
have no effect. The second edge of this file is infinite.

`--json` prints the run record instead of the summary, and `--help` lists the exit
codes. An instance that cannot be read prints an error and exits with code 1. An odd
cycle is no error here. The run record has no place for the barrier, which the library
returns.

## Rust

The crate is not published yet, so depend on it by path, or on the facade.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_graph::matching::{GeneralMatchingWorkspace, Instance, maximum_matching};
use campion_graph::{EdgeId, Graph};

// A triangle with a pendant node.
let graph = Graph::from_edges(4, &[0, 1, 2, 2], &[1, 2, 0, 3])?;

let matching = maximum_matching(&graph);
assert_eq!(matching.edges, [EdgeId::new(0), EdgeId::new(3)]);

let instance = Instance::new(&graph);
let claimed = Solution::new(matching.edges.clone(), 2).unwrap();
assert_eq!(instance.check(&claimed), Ok(()));
assert_eq!(instance.check_barrier(&matching.edges, &matching.barrier), Ok(()));

let mut workspace = GeneralMatchingWorkspace::new();
workspace.maximum_from(&graph, &[EdgeId::new(1)]);
assert_eq!(workspace.edges().len(), 2);
```

## Python

`campion.graph` builds a `Graph` from a node count and two arrays of edge ends, and
`maximum_matching` solves it with Edmonds' algorithm. This is the instance of the Rust
example:

```python
from campion import graph

triangle = graph.Graph(4, [0, 1, 2, 2], [1, 2, 0, 3])

found = graph.maximum_matching(triangle)
print(found.edges, found.mates, found.barrier)
```

```text
[0 3] [0 1 6 7] []
```

The ends may be NumPy arrays of any integer dtype or lists of integers. The result is a
`GeneralMatching`, with the fields of Rust's as read-only `int64` arrays. `mates` holds
arc ids, where arc `2e` runs along edge `e` from its first end to its second and arc
`2e + 1` runs back, and -1 marks a free node. `edges` and `barrier` are in ascending
order, and they match Rust's exactly. Python has no checker, so to check a barrier, use
the Rust one.

Everything that Rust refuses when it builds the graph raises `ValueError`: an unknown
node or ends that do not pair up. A node id outside 32 bits and an array that is not
one-dimensional do too. A `Digraph` raises `TypeError`. The solve releases the GIL and
runs to completion, so Ctrl-C has no effect until it returns. Python has no workspace or
warm start.

## C++

`campion/graph` builds a `Graph` from a node count and two spans of edge ends, and a
`GeneralMatchingWorkspace` solves it with Edmonds' algorithm. This is the instance of the
Rust example:

```cpp
#include <campion/graph/GeneralMatchingWorkspace.hpp>
#include <campion/graph/Graph.hpp>

namespace graph = campion::graph;

const std::array<uint32_t, 4> sources{0, 1, 2, 2};
const std::array<uint32_t, 4> targets{1, 2, 0, 3};

auto triangle = graph::Graph::create(4, sources, targets).ok().value();
auto workspace = graph::GeneralMatchingWorkspace::create();
workspace->maximum_matching(*triangle);
// workspace->edges() holds 0 and 3, workspace->mates() 0, 1, 6 and 7, and
// workspace->barrier() is empty.
```

A workspace is an opaque handle that keeps Rust's `GeneralMatchingWorkspace` and its last
result, so a caller can reuse it, and once warmed up it allocates nothing for a graph with
no more nodes and no more edges than one it has solved.

After a solve, the workspace's `mates()`, `edges()`, `barrier()`, `searches()` and
`blossoms()` are Rust's. `mates()` is a span of `int64_t` arc ids, where arc `2e` runs
along edge `e` from its first end to its second and arc `2e + 1` runs back, and -1 marks a
free node. `edges()` and `barrier()` are spans of `uint32_t` ids in ascending order. The
spans stay valid until the next solve or until the workspace is destroyed. Before the
first solve they are empty. The results match Rust's exactly. C++ has no checker, so to
check a barrier, use the Rust one.

Every graph has a maximum matching, so `maximum_matching` refuses nothing. It returns an
error result only as `MatchingError::Panic`, when Campion panicked, which is a bug, and
the workspace's results then have no meaning until its next solve. `Graph::create`
refuses its input with the `GraphError` values that [Kruskal's page](graph-kruskal.md#c)
lists. The solve runs to completion. C++ has no warm start.

## Measured results

These figures come from `benchmarks/graph-edmonds.toml`, which has a 60-second time limit.
They were measured at commit `419db77e` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is evidence, so it
is not committed.

```sh
just bench benchmarks/graph-edmonds.toml > target/graph-edmonds.jsonl
```

| Instance | Edges | Matching size | Microseconds |
|---|---:|---:|---:|
| `gnm-8-1.dimacs` | 20 | 4 | 17.458 |
| `gnm-1000-1.dimacs` | 1,500 | 461 | 172.000 |
| `gnm-50000-1.dimacs` | 75,000 | 23190 | 9,768.958 |

All three runs finished with an optimal outcome and no contradiction.

The manifest holds three generated graphs with 8, 1,000 and 50,000 nodes. The two large
ones have 1.5 edges per node, because the start leaves the search work to do at that
density.

The first entry's optimum comes from the oracle. The other two are too large for it,
so their known values are regression values, the solver's own results accepted by its
checker. Agreement with those two catches regressions. The manifest's test also
solves each entry again through the library and checks its barrier, which proves the
size maximum.