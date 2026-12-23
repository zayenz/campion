# Gusfield cut tree, disjoint paths and vertex connectivity

Maturity: preview. The modules are `campion_graph::cut_tree` and
`campion_graph::connectivity`, reached through the facade as `campion::graph::cut_tree`
and `campion::graph::connectivity`, and the cut tree's id in run records is
`graph.cut_tree`. Python reaches the cut tree as `campion.graph.minimum_cut_tree`, and
C++ as `campion::graph::minimum_cut_tree`. Disjoint paths and vertex connectivity have no
Python or C++ interface.

Only the cut tree is a solver with a command. Disjoint paths and vertex connectivity are
library building blocks, which [their section](#disjoint-paths-and-vertex-connectivity)
covers.

## What it does

A cut tree is a tree on the nodes of an undirected graph, with a value on each tree edge.
Taking away a tree edge splits the tree in two, and those two sets of nodes are a minimum
cut between the ends of that edge. So the minimum cut between any two nodes is the
lightest tree edge on the path between them, and n − 1 maximum flows answer all
n(n − 1)/2 pairs.

`cut_tree::Instance::new` takes a `Graph` and a weight per edge, and validates them.
`cut_tree::minimum_cut_tree` then returns a `CutTree`:

- `edges`: a `TreeEdge` with `child`, `parent` and `value` per node after node 0, which is
  the root, in ascending order of child;
- `total`: the sum of the values.

`CutTree::minimum_cut` answers a pair of nodes, and `CutTree::side` returns the cut of a
tree edge. Any `Cost` type serves.

The algorithm is Gusfield's (1990), in the form that gives a cut tree rather than only an
equivalent flow tree. Every node starts as a child of node 0. Each later node takes one
minimum cut against its current parent, on the original graph, with no contraction.
Children of the parent on the node's side move to the node. If the parent's own parent is
on that side too, the node takes the parent's place in the tree. Gomory and Hu (1961)
reach the same kind of tree by contracting the graph, which this avoids.

All n − 1 flows share one `flow::FlowWorkspace`, so a solve takes n − 1 runs of Dinitz's
algorithm and O(n²) time besides.

It is a free function with no workspace of its own, because nothing calls it in a loop
yet.

## Edges and weights

- Parallel edges add up.
- A self-loop is inert. It never crosses a cut, whatever its weight.
- A weight of zero hides an edge, so a solve takes no `View`.
- A disconnected graph gets a tree all the same, whose edges of value zero join its
  components.
- A graph of no nodes or one node has a tree of no edges and a total of zero.

The result is a function of the input, so a repeated call returns the same result.
Permuting the edges can change the tree when cuts tie, but not its total or the value of
any pair, with `i64`. A cut tree is a maximum spanning tree of the values of all pairs, and
all maximum spanning trees weigh the same. With `f64` these can differ by rounding.

## Range and errors

Entry applies the rule of `flow`: with T the total of the weights of edges that are not
self-loops, 4T must stay finite. The largest `i64` total accepted is 2⁶¹ − 1.

That also covers the tree's total, although it adds n − 1 cuts. The cut around a child
alone separates it from its parent, so a tree edge's value is at most the weight around
its child. The children are distinct and each edge has two ends, so the total is at most
2T.

`cut_tree::CutTreeError` gives the reason for a refusal:

- `WeightCount`: the slice has the wrong length.
- `InvalidWeight`: a weight is NaN, infinite or negative, even on a self-loop. `flow` and
  `cut` read an infinite weight as an edge that may not be cut, but a tree needs a finite
  value for every pair.
- `Overflow`: the weights are past the range above.

The algorithm runs to completion, so a time limit does not stop it and the runner refuses
a node limit. Through the runner its cost, the sum of the tree's values, is a summary, so
the record's status is always feasible, without a bound, and its `statistics.nodes` is
zero, because it counts no search nodes.

## `f64`

The flows follow the rules of [Dinic](graph-dinic.md), so rounding can move a value and
change which cut a flow finds. "Minimum" on this page then means minimum up to rounding.
When the weights are integers with 2T below 2⁵³, every value, the total of a cut tree and
every result of `Instance::check_minimum` are exact. So is the `SolutionChecker`'s
comparison of each value with its cut, but the sum it returns can round, because a
spanning tree that is no cut tree can total (n − 1)T. Otherwise the checks compare exactly
and are advisory: they can refuse a good tree and accept a bad one, and they prove nothing.

## Checking a result

`cut_tree::Instance` reads the raw input. Its `SolutionChecker` implementation shares
nothing with the search. It confirms that a claim is a spanning tree, recomputes the cut
each tree edge induces, and confirms that the edge has that value. It does not prove the
tree a cut tree, because each cut only bounds a value from above. A tree of heavier cuts
passes.

`Instance::check_minimum` does prove that, on `i64` and on `f64` as above. It runs a fresh
flow between the ends of each tree edge, confirms the flow with the checker of `flow`, and
requires that flow's value of the edge. A flow and a cut of equal value make that cut
minimum for the edge's ends. For any other pair, the lightest edge on the path induces a
cut between them, and a cut lighter than that edge would separate the ends of some edge on
the path, so the lightest edge is their value too. This takes n − 1 flows, as a solve does.

`cut_tree::Violation` gives the reason for a refusal. An equivalent flow tree, which has
the right value for every pair but cuts that do not match, is refused as `WrongValue`.

## When to use it

Use it when many pairs of nodes need a minimum cut, or to see how a graph falls apart at
every level of strength. For one pair, or on a directed graph, use `flow::maximum_flow`.
For only the lightest cut of all, `cut::global_minimum_cut` needs no flows.

Gomory and Hu's contraction can be faster, because its flows run on smaller graphs. This
one is here because it is small and it reuses the Dinic workspace as it stands.

## Command line

```sh
cargo run --release -p campion-cli -- graph cut-tree crates/campion-graph/tests/fixtures/two-triangles.dimacs
```

```text
status: Feasible
summary: 41
assignment: 0 10 0 10 2 1 3 10 3 10
```

`campion graph cut-tree` reads a DIMACS `p edge` file, which may be compressed as `.gz`,
`.xz` or `.zst`. The file needs an extension, but any extension will do. The `summary` line
gives the sum of the tree's values. The `assignment` line holds two numbers for each node
after the first, in file order: its parent in the tree, counting nodes from zero, and the
value of the tree edge to that parent. An edge with no cost has weight 1.

`--json` prints the run record instead of the summary, and `--help` lists the exit codes.
Weights that are negative, infinite or past the range print an error and exit with code 1,
as does a file that cannot be read.

## Rust

The crate is not published yet, so depend on it by path, or on the facade.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_graph::cut_tree::{Instance, minimum_cut_tree};
use campion_graph::{Graph, NodeId};

// Two triangles joined by one light edge.
let graph = Graph::from_edges(6, &[0, 1, 2, 3, 4, 5, 2], &[1, 2, 0, 4, 5, 3, 3])?;
let weights = [5, 5, 5, 5, 5, 5, 1];
let instance = Instance::new(&graph, &weights)?;

let tree = minimum_cut_tree(&instance);
assert_eq!(tree.minimum_cut(NodeId::new(0), NodeId::new(4)), Some(1));
assert_eq!(tree.total, 41);

assert_eq!(instance.check_minimum(&tree.edges), Ok(()));
let claimed = Solution::new(tree.edges, tree.total).unwrap();
assert_eq!(instance.check(&claimed), Ok(()));
```

## Python

`campion.graph.minimum_cut_tree` takes a `Graph` and a weight per edge. This is the
instance of the Rust example:

```python
from campion import graph

triangles = graph.Graph(6, [0, 1, 2, 3, 4, 5, 2], [1, 2, 0, 4, 5, 3, 3])

tree = graph.minimum_cut_tree(triangles, [5, 5, 5, 5, 5, 5, 1])
print(tree.total, tree.parents, tree.values, tree.minimum_cut(0, 4))
```

```text
41 [0 0 2 3 3] [10 10  1 10 10] 1
```

The ends may be NumPy arrays of any integer dtype or lists of integers. The dtype of the
weights chooses the cost type, which must be `int64` or `float64` in the machine's byte
order, and nothing is cast implicitly. A list becomes the array NumPy gives it.

A `CutTree` holds Rust's tree edges as three read-only arrays, `children`, `parents` and
`values`, whose entry `i` is the tree edge above node `i + 1`. The first two are `int64`
and `values` has the weights' dtype. `total` is an `int` or a `float`. `minimum_cut` and
`side` answer as they do in Rust, with `None` for a node the tree does not hold. All of
these match Rust's exactly, and on `float64` they are minimum only up to rounding, as
[the `f64` section](#f64) says.

Everything that Rust refuses raises `ValueError`: an unknown node, ends that do not pair
up, the wrong number of weights, an invalid weight, which includes an infinite one, or
weights past the range. An array that is not one-dimensional does too, as does a node id
outside 32 bits given to `minimum_cut` or `side`. Another dtype raises `TypeError`, as
does a `Digraph`. The solve releases the GIL and runs to completion, so Ctrl-C has no
effect until it returns.

## C++

`campion::graph::minimum_cut_tree` takes a `Graph` and a span of weights. This is the
instance of the Rust example:

```cpp
#include <campion/graph/Graph.hpp>
#include <campion/graph/Int64CutTree.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

const std::array<uint32_t, 7> sources{0, 1, 2, 3, 4, 5, 2};
const std::array<uint32_t, 7> targets{1, 2, 0, 4, 5, 3, 3};
const std::array<int64_t, 7> weights{5, 5, 5, 5, 5, 5, 1};

auto triangles = graph::Graph::create(6, sources, targets).ok().value();
auto tree = graph::minimum_cut_tree(*triangles, weights).ok().value();
// tree->total() is 41, tree->parents() holds 0, 0, 2, 3 and 3, and
// tree->minimum_cut(0, 4) is 1.
```

`minimum_cut_tree` is overloaded on the weights: an `int64_t` span gives an
`Int64CutTree`, and a `double` span a `Float64CutTree`. Nothing is converted implicitly,
and no call keeps a span.

A tree holds Rust's tree edges as three spans, `children()`, `parents()` and `values()`,
whose entry `i` is the tree edge above node `i + 1`. The first two are `uint32_t` and
`values()` has the weights' type. `total()` is their sum. `minimum_cut(first, second)`
returns a `std::optional`, and `side(child)` a `std::unique_ptr<Subtree>` whose `flags()`
say per node whether it is in the subtree of `child`. Where Rust returns `None`, the
optional is empty and the pointer null. All of these match Rust's exactly, and on `double` they are minimum
only up to rounding, as [the `f64` section](#f64) says. The spans stay valid while the
object that returned them lives.

Each refusal is an error result rather than an exception:

- `CutTreeError::WeightCount`: the span does not have one weight per edge.
- `CutTreeError::InvalidWeight`: a weight is NaN, infinite or negative, even on a
  self-loop.
- `CutTreeError::Overflow`: 4T is not finite, with T the total of the weights of edges
  that are not self-loops, as [Range and errors](#range-and-errors) describes. The largest
  `int64_t` total accepted is 2⁶¹ − 1.
- `CutTreeError::Panic`: Campion panicked, which is a bug.

The solve runs to completion.

## Disjoint paths and vertex connectivity

`connectivity::Instance` takes a `Digraph` or a `Graph` and two terminals. A source equal
to the sink, or a terminal outside the graph, is a `flow::FlowError`. All of this counts
without weights, so it is exact, and it runs to completion.

- `edge_disjoint_paths` returns paths that share no edge, with a cut of as many edges. It
  is a flow with a capacity of 1 per edge.
- `vertex_disjoint_paths` returns paths that share no inner node, with a separator. It is
  a flow on a split of the graph, in which each node becomes an entry and an exit joined
  by an arc of capacity 1, and results map back to the original nodes and edges.
- `vertex_connectivity` and `directed_vertex_connectivity` return the fewest nodes whose
  removal leaves one node, or two nodes with no way from one to the other. On a `Digraph`
  the way must follow the edges, so the graph left over is not strongly connected. A
  complete graph of n nodes has connectivity n − 1.

An edge from the source straight to the sink has no inner node, so no node can cut it. It
is a path of one arc, and the cut lists it in `direct_edges` beside the `separator`, so
paths and cut are equal in number, as Menger's theorem says.

Vertex connectivity uses Even's method (1975). It takes the nodes in id order, and finds
the fewest nodes that separate each from every node it has no arc to, until as many nodes
have been tried as the lowest count so far. A smallest separating set of k nodes misses
one of the first k + 1 nodes, so while the count is above k the method has yet to try such
a node. All the pairs share one split and one workspace, for up to (k + 1)n flows, or
twice that on a `Digraph`.

These are free functions, because nothing calls them in a loop yet. A split needs its ids
in a `u32`, so the functions on a split panic on a graph of 2³¹ nodes or more, or on one
whose split has too many edges.

`Instance::check_edge_disjoint` and `Instance::check_vertex_disjoint` read the graph alone
and prove both halves of a result. Every path must cross the cut, and the paths share
nothing the cut holds, so no set of paths can outnumber a cut. Disjoint paths as many as
the cut's size are therefore a largest set, and the cut is a smallest one. A repeated node
or edge in a cut is refused, because it would inflate the count.

A count of vertex connectivity has no certificate of that kind. The oracles
`brute_force::vertex_connectivity` and `brute_force::directed_vertex_connectivity` try
every set of nodes, up to `MAX_CUT_NODES`, which is 18, and tests compare with them.

```rust
use campion_graph::connectivity::{Instance, vertex_connectivity, vertex_disjoint_paths};
use campion_graph::{Graph, NodeId};

let square = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0])?;
assert_eq!(vertex_connectivity(&square), 2);

let instance = Instance::undirected(&square, NodeId::new(0), NodeId::new(2))?;
let found = vertex_disjoint_paths(&instance);
assert_eq!(found.paths.len(), 2);
assert_eq!(
    instance.check_vertex_disjoint(&found.paths, &found.separator, &found.direct_edges),
    Ok(())
);
```

## Measured results

These figures come from `benchmarks/graph-cut-tree.toml`, which has a 60-second time limit.
They were measured at commit `5207f0d0` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is evidence, so it
is not committed.

```sh
just bench benchmarks/graph-cut-tree.toml > target/graph-cut-tree.jsonl
```

| Instance | Tree edges | Total | Microseconds |
|---|---:|---:|---:|
| `cut-tree-4x4-1` | 15 | 19962 | 82.542 |
| `cut-tree-20x20-1` | 399 | 3868830 | 15,235.708 |
| `cut-tree-40x25-1` | 999 | 12582032 | 99,783.250 |

All three runs finished with an optimal outcome and no contradiction. Disjoint paths and
vertex connectivity have no solver id, so they were not measured.

The manifest holds three generated rings of cliques: 4 cliques of 4 nodes, 20 of 20 and 40
of 25. They are the instances of the [Stoer-Wagner](graph-stoer-wagner.md#measured-results)
manifest, whose values the lightest tree edges repeat. On the two larger instances the
cut tree took less time than Stoer-Wagner, and on the smallest it took more.

The light edges of such a tree join cliques and its heavy edges lie within them, so nodes
move between parents all through a solve. A search that never moves them returns a star
around the first node, and the manifest's test asserts that each known value is above that
star's total.

Every known value is a regression value, because the cost is a summary. The first entry's
comes from the oracle, by way of the test, which compares every pair of nodes with
`brute_force::minimum_cut`. The other two are too large for it, so their known values are
the solver's own results accepted by its checks. The
test also runs `check_minimum` on each tree, and compares its lightest edge with
Stoer-Wagner.