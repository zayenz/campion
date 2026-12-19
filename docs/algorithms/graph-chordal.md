# Chordal recognition

Maturity: preview. The module is `campion_graph::chordal`, reached through the facade as
`campion::graph::chordal`, and its id in run records is `graph.chordal`.
Python reaches it as `campion.graph.recognise_chordal`, and C++ as
`campion::graph::recognise_chordal`.

## What it does

A graph is chordal when every cycle of four or more nodes has a chord, an edge between
two nodes of the cycle that are not next to each other. Equivalently, it has a perfect
elimination order: an order of its nodes in which each node's neighbours after it are
joined to each other.

`chordal::recognise` decides whether a `Graph` is chordal. It returns a
`PerfectEliminationOrder` if it is, or a `ChordlessCycle` that proves it is not. The
cycle's `nodes` are four or more distinct nodes in walking order, each joined to the
next and the last to the first, with no other two joined.

On a chordal graph the order gives three results that are NP-hard on graphs in general:

- `PerfectEliminationOrder::maximum_clique` returns a largest clique: the node with the
  most neighbours after it in the order, and those neighbours.
- `PerfectEliminationOrder::colouring` colours greedily in the reverse of the order, so
  each node takes a colour that none of its later neighbours has. It uses as many colours
  as the largest clique has nodes, which is optimal. It returns the `Colouring` of the
  `colouring` module.
- `PerfectEliminationOrder::maximum_independent_set` takes each node in the order that no
  earlier choice is joined to, by Gavril's algorithm (SIAM Journal on Computing 1(2),
  1972). Each choice and its later neighbours form a clique that holds no other choice,
  and these cliques cover the graph, so no independent set is larger.

`PerfectEliminationOrder::order` returns the order itself, which tree decompositions use
on fill graphs.

## The algorithm

Tarjan and Yannakakis (SIAM Journal on Computing 13(3), 1984, with an addendum in 14(1),
1985) give both steps. Maximum cardinality search visits next the unvisited node with
the most visited neighbours, and the reverse of its visits is a perfect elimination
order exactly when the graph is chordal. A `BucketQueue` holds the unvisited nodes at
their count of visited neighbours. Their zero fill-in test then checks the order: each
node's later neighbours must all be joined to the first of them. Both steps take
O(n + m) time for n nodes and m edges, and so do the clique, colouring and independent
set.

When the test fails, the witness starts at the node `v` latest in the order whose later
neighbours are not a clique. The nodes after `v` induce a chordal graph, so every
chordless cycle among `v` and those nodes passes through `v`. It finds a group of nodes
after `v`, connected among themselves and none of them a neighbour of `v`, whose
neighbours next to `v` are not a clique. A shortest path through the group between two of
those neighbours that are not joined closes a chordless cycle with `v`. This takes
O(m log n) time.

## Neighbours and ties

Recognition sees the simple graph underneath. A self-loop is inert and parallel edges
join two nodes once, so neither changes whether a graph is chordal. Every result depends
only on which pairs of nodes are joined, so permuting the input edges changes no result.

The search starts at node 0. The bucket queue hands out the node that reached its count
last, so of nodes that start at the same count, the lowest id comes first. The clique is
the first node in the order with the most later neighbours, with those neighbours. The
clique and the independent set list their nodes in ascending order.

## Checking a result

`chordal::Instance` borrows a `Graph`. It reads the graph alone and shares nothing with
the algorithm:

- `Instance::check_elimination_order` confirms that an order holds every node once and
  that each node's later neighbours are joined to each other. It compares them with the
  first of them only, which suffices: working back from the end, that first neighbour's
  own later neighbours are a clique by then.
- `Instance::check_chordless_cycle` confirms that a cycle holds four or more distinct
  nodes, each joined to the next and the last to the first, and that no other two are
  joined.
- `Instance::check_independent_set` confirms that a set holds distinct nodes and that no
  edge other than a self-loop joins two of them.

They reject a claim with `chordal::Violation`. `colouring::Instance` checks the clique and
the colouring. With a valid order, no clique is larger than the largest set of a node and
its later neighbours, because every clique has a first node in the order whose later
neighbours hold the rest.

## The oracles

`campion_graph::brute_force::is_chordal` tries every set of four or more nodes for a
chordless cycle: a connected set in which each node is joined to exactly two others.
`brute_force::clique_number` and `brute_force::independence_number` try every set of
nodes. Above `MAX_INDUCED_NODES`, which is 16 nodes, they return `TooManyInducedNodes`
without searching. Tests check that the verdict agrees with `is_chordal` on small
generated multigraphs, and that on chordal ones the clique, the colour count and the
independent set match `clique_number`, `chromatic_number` and `independence_number`.

## Command line

```sh
cargo run --release -p campion-cli -- graph chordal crates/campion-graph/tests/fixtures/tiny-edge.dimacs
```

```text
status: Optimal
cost: 3
assignment: 2 1 3 0 0 1 3
```

`campion graph chordal` reads a DIMACS `p edge` file, which may be compressed as `.gz`,
`.xz` or `.zst`, and ignores each edge's weight, so an infinite weight is an edge like
any other. The file needs an extension, but any extension will do. The `cost` line is
the size of the largest clique. The `assignment` line gives the perfect elimination
order, then the nodes of the clique, with nodes counted from zero. Here nodes 0, 1 and 3
form a triangle through a parallel edge, and node 2 has only a self-loop.

A graph that is not chordal is infeasible: the command prints `status: Infeasible` and
exits with code 3. The run record has no place for the chordless cycle, which the library
returns. `--json` prints the run record instead of the summary, and `--help` lists the
exit codes. An instance that cannot be read prints an error and exits with code 1.
`statistics.nodes` is zero, because it does not search.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`graph` feature.

```rust
use campion_graph::chordal::{Instance, recognise};
use campion_graph::{Graph, NodeId};

// Two triangles that share the edge between nodes 1 and 2.
let graph = Graph::from_edges(4, &[0, 1, 2, 1, 2], &[1, 2, 0, 3, 3])?;

let order = recognise(&graph).unwrap();
assert_eq!(Instance::new(&graph).check_elimination_order(order.order()), Ok(()));
assert_eq!(order.maximum_clique().len(), 3);
assert_eq!(order.colouring().colour_count, 3);
assert_eq!(order.maximum_independent_set(), [NodeId::new(0), NodeId::new(3)]);

// A four-cycle has no chord.
let square = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0])?;
let cycle = recognise(&square).unwrap_err();
assert_eq!(Instance::new(&square).check_chordless_cycle(&cycle.nodes), Ok(()));
```

## Python

`campion.graph.recognise_chordal` gives the verdict of `recognise`, and on a chordal graph
the clique, colouring and independent set of its order. This is the instance of the Rust
example:

```python
from campion import graph

# Two triangles that share the edge between nodes 1 and 2.
diamond = graph.Graph(4, [0, 1, 2, 1, 2], [1, 2, 0, 3, 3])

order = graph.recognise_chordal(diamond)
print(order.order, order.colouring.clique, order.colouring.colour_count, order.independent_set)

# A four-cycle has no chord.
print(graph.recognise_chordal(graph.Graph(4, [0, 1, 2, 3], [1, 2, 3, 0])).nodes)
```

```text
[3 1 2 0] [1 2 3] 3 [0 3]
[1 2 3 0]
```

On a chordal graph it returns a `PerfectEliminationOrder`, whose `order` and
`independent_set` are read-only `int64` arrays and whose `colouring` is a `Colouring`, as
`greedy_colouring` returns, with the maximum clique as its `clique`. Otherwise it returns
a `ChordlessCycle`, whose `nodes` are a read-only `int64` array in walking order. The
results match Rust's exactly. Python has no checker, so to check a result, use the Rust
one. A `Digraph` raises `TypeError`. The solve releases the GIL and runs to completion, so
Ctrl-C has no effect until it returns.

## C++

`campion::graph::recognise_chordal` gives the verdict of `recognise`, and on a chordal
graph the clique, colouring and independent set of its order. This is the instance of the
Rust example:

```cpp
#include <campion/graph/ChordalOutcome.hpp>
#include <campion/graph/Colouring.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

// Two triangles that share the edge between nodes 1 and 2.
const std::array<uint32_t, 5> sources{0, 1, 2, 1, 2};
const std::array<uint32_t, 5> targets{1, 2, 0, 3, 3};

auto diamond = graph::Graph::create(4, sources, targets).ok().value();
auto found = graph::recognise_chordal(*diamond).ok().value();
// found->is_chordal() is true, found->order() holds 3, 1, 2 and 0,
// found->colouring().clique() holds 1, 2 and 3, found->colouring().colour_count()
// is 3, and found->independent_set() holds 0 and 3.

// A four-cycle has no chord.
const std::array<uint32_t, 4> square_sources{0, 1, 2, 3};
const std::array<uint32_t, 4> square_targets{1, 2, 3, 0};
auto square = graph::Graph::create(4, square_sources, square_targets).ok().value();
auto cycle = graph::recognise_chordal(*square).ok().value();
// cycle->is_chordal() is false, and cycle->cycle() holds 1, 2, 3 and 0.
```

It returns a `ChordalOutcome`. On a chordal graph `is_chordal()` is true, `cycle()` is
empty, `order()` and `independent_set()` are spans of `uint32_t`, and `colouring()` is a
`Colouring`, as `greedy_colouring` returns, with the maximum clique as its `clique()`.
Otherwise `cycle()` holds a chordless cycle in walking order, and the other spans and the
colouring are empty. Every span and the colouring live as long as the outcome. Rust has no
workspace for the search, so neither does C++. The results match Rust's exactly.
C++ has no checker, so to check a result, use the Rust one. The call returns an error
result only as `OrderError::Panic`, when Campion panicked, which is a bug.
`Graph::create` refuses its input with the `GraphError` values that
[Kruskal's page](graph-kruskal.md#c) lists. The solve runs to completion.

## Measured results

These figures come from `benchmarks/graph-chordal.toml`, which has a 60-second time limit.
They were measured at commit `27c45e97` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is evidence, so it
is not committed.

```sh
just bench benchmarks/graph-chordal.toml > target/graph-chordal.jsonl
```

| Instance | Nodes | Edges | Largest clique | Microseconds |
|---|---:|---:|---:|---:|
| `random-chordal-16-4.dimacs` | 16 | 29 | 5 | 49.750 |
| `k-tree-2000-8.dimacs` | 2,000 | 15,964 | 9 | 433.958 |
| `random-chordal-20000-12.dimacs` | 20,000 | 39,744 | 9 | 2,551.500 |

All three runs finished with an optimal outcome and no contradiction.

The manifest holds three generated chordal graphs, because a graph that is not chordal is
infeasible and a manifest's instances must be feasible. Every value is proven: the first
entry's by the clique oracle, the k-tree's by its structure, because its largest cliques
have k + 1 nodes, and the large random chordal graph's by its certificate, a perfect
elimination order with a clique as large as the largest that the order gives. The large
graph's value is the solver's own, so the manifest records it as a regression value.

`just crosscheck` runs the command on the same instances and compares the verdict with
NetworkX's `is_chordal`, and the clique size with the largest of
`chordal_graph_cliques`.
