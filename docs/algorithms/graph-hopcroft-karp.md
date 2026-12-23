# Hopcroft-Karp maximum bipartite matching

Maturity: preview. The module is `campion_graph::matching`, reached through the facade
as `campion::graph::matching`, and its id in run records is `graph.hopcroft_karp`.
Python reaches it as `campion.graph.maximum_bipartite_matching`, and C++ as
`campion::graph::MatchingWorkspace`.

## What it does

`matching::maximum_bipartite_matching` takes a `Graph` and its `Sides` and returns
a `BipartiteMatching`:

- `mates`: per node, the arc leaving it along its matched edge, or `None` if it is
  free.
- `edges`: the matched edges in ascending id order.
- `cover`: a König cover in ascending id order, which proves the matching maximum.

`matching::MatchingWorkspace` runs the same solve on buffers that it keeps between
calls, for a caller with a solve in its own loop. Once warm, it allocates nothing
for a graph with no more nodes and no more edges than it has already seen.

A two-sided minimum-degree start matches most nodes, and it is exact on forests,
because it picks leaves first. Hopcroft-Karp then repeats search phases until no
augmenting path remains. A phase finds a maximal set of disjoint shortest
augmenting paths, and the Duff-Wiberg pass adds further disjoint paths of any
length from the free right nodes that remain. This takes O(√n m) time for n nodes
and m edges. No step recurses, so a long path cannot exhaust the stack.

`MatchingWorkspace::phases` returns how many phases the last solve ran, and
`MatchingWorkspace::searches` how many augmenting path searches. The start is strong
enough that random graphs often need none.

The sources are Hopcroft and Karp (1973), Duff and Wiberg (1988), and Duff, Kaya
and Uçar (2011). The `matching` module documentation cites them in full.

## Masks and repair

A `Mask` holds one flag per node or per edge, and a `View` names a node mask, an edge
mask or both. A view hides nodes and edges from a solve without changing the graph.
An edge with a hidden end is hidden too. `View::ALL` shows everything.

`MatchingWorkspace::maximum_bipartite_in` solves what a view shows, from scratch.
`MatchingWorkspace::repair` does the same from the matching the workspace holds: it
drops the pairs that are no longer valid and augments from what remains, with no
minimum-degree start. This serves an alldifferent propagator, which keeps one graph
over the initial domains and hides edges as they shrink. A warm repair allocates
nothing.

The held matching is only a seed. It may come from an earlier view or from another
graph, and a stale seed costs time, never correctness. A caller that backtracks
restores its mask and repairs, with no need to restore the workspace. A repair
returns a matching of the same size as a fresh solve, though perhaps with other
edges.

Each repair still checks `Sides` against the view in O(m) time, so it is cheap in
searches rather than sublinear in the graph.

## Sides, self-loops and parallel edges

`Sides::new` checks a split given as one flag per node, and `two_colour` derives
one. A disconnected graph has many valid splits, and any of them gives a matching
of the same size. `Sides::in_view` checks a split against the visible edges only,
because a view can be bipartite when its graph is not.

- A self-loop is inert. It is never matched and it needs no covering, and it does
  not stop a graph from being bipartite.
- Parallel edges stay distinct, and a matching uses at most one of them. A mate is
  an arc, so it says which one.
- An isolated node stays free. On the left, it stays out of the cover too.

The result is a function of the input, so a repeated call returns the same edges.
Edge ids follow input order, so permuting the input can change which of several
maximum matchings comes back, and only the size stays the same.

## Errors

`SidesError` reports `Sides` that do not fit the graph, because they were checked
against another graph. `SidesError::NodeCount` means that there is not one flag per
node, and `SidesError::EdgeInsideSide` names the lowest edge with both ends on one
side. `SidesError::View` holds a `ViewError`, which means that a mask does not have
one flag per node or edge. Every solve checks this first, in O(m) time. A workspace
then keeps its previous result.

An empty graph is not an error, and neither is a graph with no edges. An empty matching
always exists. The algorithm runs to completion, so a time limit does not stop it and
the runner refuses a node limit. The outcome through the runner is always optimal, never
infeasible. Its `statistics.nodes` is zero, because it counts no search nodes.

## Checking a result

`matching::Instance` borrows a graph, and it needs neither `Sides` nor any solver.
It has two checks, and they differ in what they prove.

It implements `campion_core::SolutionChecker`, with a list of edge ids as the
assignment and the matching's size as the cost. This confirms that the edges are a
matching. It does not prove the matching maximum, unlike the spanning forest
checker, because a set of edges alone is no proof here.

`Instance::check_cover` does prove it. It takes the edges and a cover, and requires
that the cover's nodes are distinct, that they hold an end of every edge other than
a self-loop, and that they are as many as the edges. Each matched edge then needs a
cover node of its own, and so does the edge of any other matching, so none is
larger. The proof holds on any graph, although only a bipartite graph always has
such a cover.

`Instance::in_view` makes both checks against a view: a matching may not use a
hidden edge, and a cover need not cover one.

`matching::Violation` gives the reason for a refusal. `check` also refuses a claim
whose size is wrong.

## The oracle

`campion_graph::brute_force::maximum_matching_size` tries every set of disjoint
edges and returns the size of the largest, on any graph, and tests compare the
solver with it. Above `MAX_EDGES`, which is 24 edges that are not self-loops, it
returns `TooManyEdges` without searching. It is a library function beside the
spanning forest oracle, and it has no adapter or command of its own.

## When to use it

Use it for a maximum matching of a bipartite graph. Use `MatchingWorkspace` when
you solve repeatedly, and the free function otherwise. Use `repair` when each solve
differs little from the one before. Use the oracle in tests and not as a solver.

## Command line

```sh
cargo run --release -p campion-cli -- graph bipartite-matching crates/campion-graph/tests/fixtures/tiny-bipartite.dimacs
```

```text
status: Optimal
cost: 2
assignment: 0 2
```

`campion graph bipartite-matching` reads a DIMACS `p edge` file, which may be
compressed as `.gz`, `.xz` or `.zst`, and derives the sides with `two_colour`. The
file needs an extension, but any extension will do. The `cost` line gives the
matching's size, which is the problem's objective value, and the problem maximises
it. The `assignment` line lists the matched edges' ids, which count from zero in
file order.

An edge whose cost is `9223372036854775807` is infinite, so it is absent, and the
graph is coloured without it. Other costs have no effect. The last edge of this file
is infinite, and it would otherwise close an odd cycle.

`--json` prints the run record instead of the summary, and `--help` lists the exit
codes. A graph with an odd cycle prints an error such as `the graph has an odd cycle
of 3 edges` and exits with code 1, as does an instance that cannot be read.

## Rust

The crate is not published yet, so depend on it by path, or on the facade.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_graph::matching::{Instance, MatchingWorkspace, maximum_bipartite_matching};
use campion_graph::{EdgeId, Graph, two_colour};

let path = Graph::from_edges(4, &[0, 1, 2], &[1, 2, 3])?;
let sides = two_colour(&path)?;

let matching = maximum_bipartite_matching(&path, &sides)?;
assert_eq!(matching.edges, [EdgeId::new(0), EdgeId::new(2)]);

let instance = Instance::new(&path);
let claimed = Solution::new(matching.edges.clone(), 2).unwrap();
assert_eq!(instance.check(&claimed), Ok(()));
assert_eq!(instance.check_cover(&matching.edges, &matching.cover), Ok(()));

let mut workspace = MatchingWorkspace::new();
workspace.maximum_bipartite(&path, &sides)?;
assert_eq!(workspace.edges(), matching.edges);
```

## Python

`campion.graph` builds a `Graph` from a node count and two arrays of edge ends, and
`maximum_bipartite_matching` solves it with Hopcroft-Karp, given the sides. This is the
instance of the Rust example:

```python
from campion import graph

path = graph.Graph(4, [0, 1, 2], [1, 2, 3])

found = graph.maximum_bipartite_matching(path, [False, True, False, True])
print(found.edges, found.mates, found.cover)
```

```text
[0 2] [0 1 4 5] [0 2]
```

The ends may be NumPy arrays of any integer dtype or lists of integers. `is_right` holds
one `bool` per node, `True` for the right side, as a list or a NumPy `bool` array, and
its elements are not cast. Python has no `two_colour`, so the caller names the sides.

The result is a `BipartiteMatching`, with the fields of Rust's as read-only `int64`
arrays. `mates` holds arc ids, where arc `2e` runs along edge `e` from its first end to
its second and arc `2e + 1` runs back, and -1 marks a free node. `edges` and `cover` are
in ascending order, and they match Rust's exactly. Python has no checker, so to check a
cover, use the Rust one.

Everything that Rust refuses raises `ValueError`: an unknown node in the graph, ends that
do not pair up, sides without one flag per node, or an edge other than a self-loop with
both ends on one side. A node id outside 32 bits and an array that is not one-dimensional
do too. Sides that are not a sequence of `bool` raise `TypeError`, as does a `Digraph`.
The solve releases the GIL and runs to completion, so Ctrl-C has no effect until it
returns. Python has no workspace, view or repair.

## C++

`campion/graph` builds a `Graph` from a node count and two spans of edge ends, and a
`MatchingWorkspace` solves it with Hopcroft-Karp, given the sides. This is the instance of
the Rust example:

```cpp
#include <campion/graph/Graph.hpp>
#include <campion/graph/MatchingWorkspace.hpp>

namespace graph = campion::graph;

const std::array<uint32_t, 3> sources{0, 1, 2};
const std::array<uint32_t, 3> targets{1, 2, 3};
const std::array<bool, 4> is_right{false, true, false, true};

auto path = graph::Graph::create(4, sources, targets).ok().value();
auto workspace = graph::MatchingWorkspace::create();
workspace->maximum_bipartite_matching(*path, is_right);
// workspace->edges() holds 0 and 2, workspace->mates() 0, 1, 4 and 5, and
// workspace->cover() 0 and 2.
```

A workspace is an opaque handle that keeps Rust's `MatchingWorkspace` and its last result,
so a caller can reuse it, and once warmed up it allocates nothing for a graph with no more
nodes and no more edges than one it has solved. `is_right` holds one `bool` per node,
`true` for the right side. C++ has no `two_colour`, so the caller names the sides. No call
keeps a span.

After a solve, the workspace's `mates()`, `edges()`, `cover()`, `phases()` and
`searches()` are Rust's. `mates()` is a span of `int64_t` arc ids, where arc `2e` runs
along edge `e` from its first end to its second and arc `2e + 1` runs back, and -1 marks a
free node. `edges()` and `cover()` are spans of `uint32_t` ids in ascending order. The
spans stay valid until the next solve or until the workspace is destroyed. Before the
first solve they are empty. The results match Rust's exactly. C++ has no checker, so to
check a cover, use the Rust one.

Each refusal is an error result rather than an exception, and leaves the workspace's
previous result in place:

- `SidesError::FlagCount`: `is_right` does not have one flag per node.
- `SidesError::EdgeInsideSide`: an edge other than a self-loop has both ends on one side.
- `SidesError::Panic`: Campion panicked, which is a bug. The workspace's results have no
  meaning until its next solve.

`Graph::create` refuses its input with the `GraphError` values that
[Kruskal's page](graph-kruskal.md#c) lists. The solve runs to completion. C++ has no
view or repair.

## Measured results

These figures come from `benchmarks/graph-hopcroft-karp.toml`, which has a 60-second time limit.
They were measured at commit `419db77e` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is evidence, so it
is not committed.

```sh
just bench benchmarks/graph-hopcroft-karp.toml > target/graph-hopcroft-karp.jsonl
```

| Instance | Edges | Matching size | Microseconds |
|---|---:|---:|---:|
| `bipartite-8-1.dimacs` | 20 | 8 | 21.000 |
| `bipartite-1000-1.dimacs` | 4,000 | 973 | 286.209 |
| `bipartite-50000-1.dimacs` | 150,000 | 46284 | 16,318.667 |

All three runs finished with an optimal outcome and no contradiction.

The manifest holds three generated bipartite graphs with 8, 1,000 and 50,000 nodes on
each side.

The first entry's optimum comes from the oracle. The other two are too large for it,
so their known values are regression values, the solver's own results accepted by its
checker. Agreement with those two catches regressions. The manifest's test also
solves each entry again through the library and checks its König cover, which proves
the size maximum.