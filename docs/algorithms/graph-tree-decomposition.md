# Min-fill and min-degree tree decompositions

Maturity: preview. The module is `campion_graph::tree_decomposition`, reached through the
facade as `campion::graph::tree_decomposition`, and its ids in run records are
`graph.min_fill` and `graph.min_degree`. MCS-M is not measured or registered on its own.
Python reaches min-fill and min-degree as `campion.graph.tree_decomposition`, and C++ as
`campion::graph::tree_decomposition`.

## What it does

A tree decomposition of a graph is a tree whose nodes are bags of graph nodes, such that
every graph node is in some bag, both ends of every edge share some bag, and the bags that
hold any one graph node form a connected subtree. Its width is the size of its largest bag
minus one, and the treewidth of a graph is the least width of its tree decompositions.
Finding the treewidth is NP-hard, so the module gives an upper bound with two greedy
heuristics.

Eliminating a node joins its remaining neighbours to each other with fill edges and
removes it. Eliminating every node in some order gives a chordal fill graph and a tree
decomposition:

- `tree_decomposition::min_fill` eliminates next the node that adds the fewest fill
  edges.
- `tree_decomposition::min_degree` eliminates next the node with the fewest remaining
  neighbours.

Each returns an `Elimination`:

- `order`, every node once, in the order of elimination.
- `fill_edges`, each with its lower node first, in the order they were added. With the
  graph's edges they form a chordal graph, of which `order` is a perfect elimination
  order.
- `decomposition`, a `TreeDecomposition` whose bag `i` holds `order[i]` and its later
  neighbours in the fill graph, in ascending order. Its `edges` join bags by index, and
  `width` returns the size of its largest bag minus one, or zero if there are no bags.

On a chordal graph min-fill eliminates only nodes whose neighbours are already joined, so
it adds no fill and its width is the treewidth, the size of the largest clique minus one.
Min-degree can add fill on a chordal graph: on two four-node cliques joined through a node
of degree two, it eliminates that node first and joins its neighbours. Its width there is
only an upper bound, though on a k-tree, where every node of the least degree has its
neighbours joined, it is exact too.

`campion_graph::EliminationGraph` is the building block underneath. It holds the simple
graph, and `eliminate` adds a node's fill edges, removes it and returns an
`EliminationStep` with its neighbours, the fill edges and the remaining nodes whose
degree or fill count may have changed. It keeps each remaining node's `degree` and
`fill_count`, the pairs of its neighbours that are not joined, current. Other elimination
orders can be built on it.

## The algorithm

Both are the greedy heuristics that Bodlaender and Koster survey (Treewidth computations
I. Upper bounds, Information and Computation 208(3), 2010). The elimination graph keeps
every remaining node's degree and fill count current as fill edges arrive and nodes leave,
and an ordered set holds the remaining nodes by count and id. After each elimination only
the nodes it reports move in the set. Eliminating a node of `d` remaining neighbours takes
O(d² Δ) time for the largest degree Δ in the fill graph.

Each bag joins the bag of its earliest-eliminated other member, its parent in the
elimination tree. A bag with no other member, the last of its connected component, joins
the last bag, so a graph of several components still gives one tree.

## Neighbours and ties

Both heuristics see the simple graph underneath. A self-loop is inert and parallel edges
join two nodes once. Of the nodes with the fewest fill edges, or the fewest remaining
neighbours, each eliminates the one with the lowest id. Every result depends only on which
pairs of nodes are joined, so permuting the input edges changes neither order nor width.

## Checking a result

`tree_decomposition::Instance` borrows a `Graph`. Its `check_tree_decomposition` reads the
graph and the decomposition alone and shares nothing with the heuristics. It confirms that
the bags hold distinct nodes of the graph, that the edges join existing bags and form a
tree, one edge fewer than there are bags and every bag reached from the first, that every
node is in some bag, that both ends of every edge other than a self-loop share a bag, and
that the bags holding each node are connected in the tree. A node's bags are connected
exactly when the tree has one edge fewer between them than there are of them. It rejects a
claim with `tree_decomposition::Violation`.

## The oracle

`campion_graph::brute_force::treewidth` finds the treewidth as the least width over all
elimination orders. For every set of nodes it finds the least width of eliminating that set
first, over the choice of its last node, which in the fill graph is joined to the nodes
outside the set that it reaches through the set. Above `MAX_TREEWIDTH_NODES`, which is 16
nodes, it returns `TooManyTreewidthNodes` without searching. Tests check that both
heuristics give decompositions the checker accepts, never narrower than the oracle, on
small generated multigraphs, and that min-fill meets it on small chordal graphs.

## Command line

```sh
cargo run --release -p campion-cli -- graph tree-decomposition crates/campion-graph/tests/fixtures/tiny-edge.dimacs
```

```text
status: Optimal
cost: 2
assignment: 0 1 2 3
```

`campion graph tree-decomposition` reads a DIMACS `p edge` file or a PACE `.gr` file,
which may be compressed as `.gz`, `.xz` or `.zst`, and ignores each edge's weight, so an
infinite weight is an edge like any other. The `p` line decides between them, so the file
needs an extension, but any extension will do. It also reads edge lists, Matrix Market
and METIS files, as `campion graph triangles` does. `--algorithm` chooses `min-fill`, the
default, or `min-degree`. The `cost` line is the width. The
`assignment` line gives the elimination order, with nodes counted from zero, from which
the bags follow. Here nodes 0, 1 and 3 form a triangle through a parallel edge, and node 2
has only a self-loop.

The degeneracy bounds the treewidth from below, so the command reports `Feasible` with the
degeneracy as the lower bound, or `Optimal` when the width meets it, as here. A tree
decomposition always exists, so it never reports infeasible. `--json` prints the run
record instead of the summary, and `--help` lists the exit codes. An instance that cannot
be read prints an error and exits with code 1. `statistics.nodes` is zero, because it does
not search.

`--td FILE` also writes the tree decomposition to `FILE` in the PACE `.td` format, with
nodes and bags counted from one. The command finds the decomposition again to write it,
and a file it cannot write prints an error and exits with code 1 before it solves.

## PACE files

`campion_graph::formats::pace_gr` reads and writes the graphs of the PACE treewidth
challenge: a `p tw NODES EDGES` line and one `FIRST SECOND` line per edge, with nodes
counted from one. Its reader also reads the PACE 2019 vertex cover graphs, whose line
says `p td`, and refuses any other problem. `formats::read_graph` sends both to it. `formats::pace_td` reads and writes `.td` files: an `s td BAGS LARGEST NODES`
line, one `b BAG NODE...` line per bag and one `FIRST SECOND` line per tree edge, as a
`GraphDecomposition` of the node count and a `TreeDecomposition`. Its reader checks the
layout, a line for every bag and a largest bag of the declared size, and leaves the
rest to `check_tree_decomposition`, so a decomposition from another tool can be checked
against its graph:

```rust
use campion_graph::formats::{pace_gr, pace_td};
use campion_graph::tree_decomposition::Instance;

let graph = pace_gr::read(b"p tw 3 2\n1 2\n2 3\n")?;
let read = pace_td::read(b"s td 2 2 3\nb 1 1 2\nb 2 2 3\n1 2\n")?;
assert_eq!(Instance::new(&graph).check_tree_decomposition(&read.decomposition), Ok(()));
```

A malformed file is a `ReadError` naming its line.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`graph` feature.

```rust
use campion_graph::Graph;
use campion_graph::tree_decomposition::{Instance, min_degree, min_fill};

// A four-cycle needs one fill edge, which gives width 2.
let square = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0])?;

let elimination = min_fill(&square);
assert_eq!(elimination.fill_edges.len(), 1);
assert_eq!(elimination.decomposition.width(), 2);
assert_eq!(Instance::new(&square).check_tree_decomposition(&elimination.decomposition), Ok(()));
assert_eq!(min_degree(&square).decomposition.width(), 2);
```

## Python

`campion.graph.tree_decomposition` runs one heuristic, whose `algorithm` is `"min_fill"`,
the default, or `"min_degree"`. MCS-M stays Rust-only. This is the instance of the Rust
example:

```python
from campion import graph

# A four-cycle needs one fill edge, which gives width 2.
square = graph.Graph(4, [0, 1, 2, 3], [1, 2, 3, 0])

found = graph.tree_decomposition(square)
print(found.width, found.order, found.bag_nodes, found.bag_offsets)
print(found.edges.tolist())
print(graph.tree_decomposition(square, "min_degree").width)
```

```text
2 [0 1 2 3] [0 1 3 1 2 3 2 3 3] [0 3 6 8 9]
[[0, 1], [1, 2], [2, 3]]
2
```

It returns a `TreeDecomposition`. Bag `i` holds `order[i]` and its later neighbours in the
fill graph, which are `bag_nodes[bag_offsets[i]:bag_offsets[i + 1]]`, and each row of
`edges`, of shape `(k, 2)`, joins two bags by index. All four are read-only `int64`
arrays, and `width` is an `int`. Python does not return the fill edges. The results match
Rust's exactly. Python has no checker, so to check a result, use the Rust one. An unknown
algorithm raises `ValueError` and a `Digraph` raises `TypeError`. The solve releases the
GIL and runs to completion, so Ctrl-C has no effect until it returns.

## C++

`campion::graph::tree_decomposition` runs one heuristic, whose `DecompositionAlgorithm`
is `MinFill` or `MinDegree`. MCS-M stays Rust-only. This is the instance of the Rust
example:

```cpp
#include <campion/graph/DecompositionAlgorithm.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/graph/TreeDecomposition.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

// A four-cycle needs one fill edge, which gives width 2.
const std::array<uint32_t, 4> sources{0, 1, 2, 3};
const std::array<uint32_t, 4> targets{1, 2, 3, 0};

auto square = graph::Graph::create(4, sources, targets).ok().value();
auto found = graph::tree_decomposition(*square, graph::DecompositionAlgorithm::MinFill).ok().value();
// found->width() is 2, found->order() holds 0, 1, 2 and 3, found->bag_nodes()
// holds 0, 1, 3, 1, 2, 3, 2, 3 and 3, found->bag_offsets() holds 0, 3, 6, 8
// and 9, found->edge_sources() holds 0, 1 and 2, and found->edge_targets()
// holds 1, 2 and 3.
auto by_degree = graph::tree_decomposition(*square, graph::DecompositionAlgorithm::MinDegree).ok().value();
// by_degree->width() is 2.
```

It returns a `TreeDecomposition`. Bag `i` holds `order()[i]` and its later neighbours in
the fill graph, which are the entries of `bag_nodes()` from `bag_offsets()[i]` up to, but
not including, `bag_offsets()[i + 1]`, and tree edge `j` joins bags `edge_sources()[j]`
and `edge_targets()[j]`, so `Graph::create` can build the tree from them. The offsets
are `size_t`, the other spans `uint32_t`, and `width()` is a `uint32_t`. Every span lives
as long as the decomposition. C++ does not return the fill edges, and Rust has no
workspace for the elimination, so neither does C++. The results match Rust's exactly.
C++ has no checker, so to check a result, use the Rust one. The call returns an error
result only as `OrderError::Panic`, when Campion panicked, which is a bug.
`Graph::create` refuses its input with the `GraphError` values that
[Kruskal's page](graph-kruskal.md#c) lists. The solve runs to completion.

## Measured results

These figures come from `benchmarks/graph-min-fill.toml` and
`benchmarks/graph-min-degree.toml`, which each have a 60-second time limit. They were measured at commit `27c45e97` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is evidence, so it
is not committed.

```sh
just bench benchmarks/graph-min-fill.toml > target/graph-min-fill.jsonl
just bench benchmarks/graph-min-degree.toml > target/graph-min-degree.jsonl
```

| Heuristic | Instance | Nodes | Edges | Width | Microseconds |
|---|---|---:|---:|---:|---:|
| min-fill | `random-chordal-16-4.dimacs` | 16 | 29 | 4 | 114.375 |
| min-fill | `k-tree-1000-8.dimacs` | 1,000 | 7,964 | 8 | 6,349.791 |
| min-fill | `random-chordal-2000-12.dimacs` | 2,000 | 3,861 | 5 | 2,337.917 |
| min-degree | `k-tree-16-4.dimacs` | 16 | 54 | 4 | 123.333 |
| min-degree | `k-tree-1000-8.dimacs` | 1,000 | 7,964 | 8 | 6,313.750 |
| min-degree | `k-tree-2000-8.dimacs` | 2,000 | 15,964 | 8 | 24,689.792 |

All six runs finished with an optimal outcome and no contradiction.

The min-fill manifest holds three generated chordal graphs and the min-degree manifest
three generated k-trees. A heuristic's width can depend on how it breaks ties, so each
manifest holds graphs on which it does not: min-fill adds no fill on a chordal graph, and
min-degree none on a k-tree. Every optimum is proven: the first entry's by the treewidth
oracle, a k-tree's by its structure, because its largest cliques have k + 1 nodes, and the
large random chordal graph's by its certificate, a valid decomposition one narrower than
the largest clique. Each run proves its optimum itself, because the degeneracy of a
chordal graph meets its treewidth.

`just crosscheck` runs the command on the same instances and compares each width with
NetworkX's `treewidth_min_fill_in` or `treewidth_min_degree`.
