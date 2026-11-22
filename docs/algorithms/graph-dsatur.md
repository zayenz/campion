# Greedy colouring

Maturity: preview. The module is `campion_graph::colouring`, reached through the facade as
`campion::graph::colouring`, and its id in run records is `graph.dsatur`.
Python reaches it as `campion.graph.greedy_colouring`, and C++ as
`campion::graph::greedy_colouring`.

## What it does

A colouring gives each node a colour so that no edge joins two nodes of one colour. The
chromatic number is the fewest colours a colouring can use, and finding it is NP-hard.
The module colours in polynomial time with four greedy heuristics. Each returns a
`Colouring`:

- `colours`, one per node, numbered from zero.
- `colour_count`, the number of colours, every one below it used, or zero for a graph
  with no nodes.

The heuristics:

- `colouring::dsatur`, Brélaz's DSATUR (Communications of the ACM 22(4), 1979), colours
  next the node whose neighbours already have the most distinct colours. It colours every
  bipartite graph with at most two colours. It is the solver's default.
- `colouring::largest_first`, Welsh and Powell's order, colours by falling degree.
- `colouring::smallest_last`, Matula and Beck's order, colours in the reverse of the
  degeneracy order from `degeneracy::core_decomposition`, so it uses at most the
  degeneracy plus one colours.
- `colouring::rlf`, Leighton's recursive largest first, builds one colour at a time. It
  starts each colour at the uncoloured node with the most uncoloured neighbours, then adds
  the candidate with the most neighbours that the colour has already shut out.

Each gives a node the lowest colour that none of its neighbours has, so none uses more
than the maximum degree plus one colours.

`colouring::greedy_clique` finds a clique greedily: it starts at a node of largest degree
and keeps adding the node of largest degree joined to every node so far. A clique needs a
colour per node, so its size is a lower bound on the chromatic number. When a colouring
uses as many colours as the clique has nodes, both are optimal.

DSATUR holds the uncoloured nodes in a `BucketQueue` at their saturation, and RLF holds
each colour's candidates in one at their count of shut-out neighbours. DSATUR takes
O(n log n + m) time for n nodes and m edges, up to the hashing that records which colours
each node has seen. RLF takes O(k(n + m)) for k colours. Largest-first sorts the nodes
once, in O(n log n + m), and smallest-last peels them once, in O(n + m).

## Neighbours and ties

The heuristics see the simple graph underneath. A self-loop is inert, so a node is never
its own neighbour, and parallel edges join two nodes once. Every result depends only on
which pairs of nodes are joined, so permuting the input edges changes no colouring and no
clique.

Ties break by node id. Largest-first colours nodes of equal degree by rising id, and the
clique adds the lowest id of equal degree. Smallest-last keeps the ties of the peeling.
The bucket queue of DSATUR and RLF hands out the candidate that reached its priority
last, and both raise neighbours by falling id, so of the candidates one step raises to a
priority, and of those that start at one, the lowest id comes out first. DSATUR starts
with the nodes of largest degree first.

## Checking a result

`colouring::Instance` borrows a `Graph`. It reads the graph alone and shares nothing with
the heuristics:

- `Instance::check_colouring` confirms that a colouring gives each node a colour, that no
  edge other than a self-loop joins two nodes of one colour, and that the claimed count is
  the number of distinct colours.
- `Instance::check_clique` confirms that a clique holds distinct nodes of the graph, and
  that an edge joins every pair of them.

They reject a claim with `colouring::Violation`.

## The oracle

`campion_graph::brute_force::chromatic_number` finds the fewest colours over every set of
nodes: a set needs one more colour than what remains after taking out an independent
subset that holds its lowest node. Above `MAX_CHROMATIC_NODES`, which is 16 nodes, it
returns `TooManyChromaticNodes` without searching. Tests check that no heuristic beats it
and no greedy clique exceeds it on small generated graphs.

## Command line

```sh
cargo run --release -p campion-cli -- graph colouring crates/campion-graph/tests/fixtures/tiny-edge.dimacs
```

```text
status: Optimal
cost: 3
assignment: 0 1 0 2 0 1 3
```

`campion graph colouring` reads a DIMACS `p edge` file, which may be compressed as `.gz`,
`.xz` or `.zst`, and ignores each edge's weight, so an infinite weight is an edge like any
other. The file needs an extension, but any extension will do. `--algorithm` selects
`dsatur`, the default, `largest-first`, `smallest-last` or `rlf`, and the run record's
solver configuration names it. The `cost` line is the number of colours. The
`assignment` line gives each node's colour, then the nodes of the greedy clique, with
nodes counted from zero. Here nodes 0, 1 and 3 form a triangle through a parallel edge,
and node 2 has only a self-loop, so it takes the first colour.

The outcome is feasible, with the clique's size as the record's `lower_bound`, or
optimal when the colouring uses no more colours than the clique has nodes. It is never
infeasible. `--json` prints the run record instead of the summary, and `--help` lists the
exit codes. An instance that cannot be read prints an error and exits with code 1.
`statistics.nodes` is zero, because it does not search.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`graph` feature.

```rust
use campion_graph::Graph;
use campion_graph::colouring::{Instance, dsatur, greedy_clique};

// A triangle with a pendant node 3 on node 0.
let graph = Graph::from_edges(4, &[0, 1, 2, 0], &[1, 2, 0, 3])?;

let colouring = dsatur(&graph);
assert_eq!(colouring.colours, [0, 1, 2, 1]);
assert_eq!(colouring.colour_count, 3);
let clique = greedy_clique(&graph);
assert_eq!(clique.len(), 3);

let instance = Instance::new(&graph);
assert_eq!(instance.check_colouring(&colouring.colours, colouring.colour_count), Ok(()));
assert_eq!(instance.check_clique(&clique), Ok(()));
```

## Python

`campion.graph.greedy_colouring` runs one heuristic and the greedy clique, as the command
line does. Its `algorithm` is `"dsatur"`, the default, `"largest_first"`,
`"smallest_last"` or `"rlf"`. This is the instance of the Rust example:

```python
from campion import graph

# A triangle with a pendant node 3 on node 0.
triangle = graph.Graph(4, [0, 1, 2, 0], [1, 2, 0, 3])

colouring = graph.greedy_colouring(triangle)
print(colouring.colours, colouring.colour_count, colouring.clique)
print(graph.greedy_colouring(triangle, "rlf").colour_count)
```

```text
[0 1 2 1] 3 [0 1 2]
3
```

It returns a `Colouring`, whose `colours` and `clique` are read-only `int64` arrays and
whose `colour_count` is an `int`. The clique is the one `greedy_clique` gives, so a
colour count equal to its length proves the colouring optimal. The results match Rust's
exactly. Python has no checker, so to check a result, use the Rust one. An unknown
algorithm raises `ValueError` and a `Digraph` raises `TypeError`. The solve releases the
GIL and runs to completion, so Ctrl-C has no effect until it returns.

## C++

`campion::graph::greedy_colouring` runs one heuristic and the greedy clique, as the
command line does. Its `ColouringAlgorithm` is `Dsatur`, `LargestFirst`, `SmallestLast`
or `Rlf`. This is the instance of the Rust example:

```cpp
#include <campion/graph/Colouring.hpp>
#include <campion/graph/ColouringAlgorithm.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

// A triangle with a pendant node 3 on node 0.
const std::array<uint32_t, 4> sources{0, 1, 2, 0};
const std::array<uint32_t, 4> targets{1, 2, 0, 3};

auto triangle = graph::Graph::create(4, sources, targets).ok().value();
auto colouring = graph::greedy_colouring(*triangle, graph::ColouringAlgorithm::Dsatur).ok().value();
// colouring->colours() holds 0, 1, 2 and 1, colouring->colour_count() is 3, and
// colouring->clique() holds 0, 1 and 2.
auto rlf = graph::greedy_colouring(*triangle, graph::ColouringAlgorithm::Rlf).ok().value();
// rlf->colour_count() is 3.
```

It returns a `Colouring`, whose `colours()` and `clique()` are spans of `uint32_t` that
live as long as it does, and whose `colour_count()` is a `uint32_t`. The clique is the
one `greedy_clique` gives, so a colour count equal to its size proves the colouring
optimal. Rust has no workspace for the heuristics, so neither does C++. The results match
Rust's exactly. C++ has no checker, so to check a result, use the Rust one. The call returns an error
result only as `OrderError::Panic`, when Campion panicked, which is a bug.
`Graph::create` refuses its input with the `GraphError` values that
[Kruskal's page](graph-kruskal.md#c) lists. The solve runs to completion.

## Measured results

These figures come from `benchmarks/graph-dsatur.toml`, which has a 60-second time limit
and measures DSATUR, the default. They were measured at commit `27c45e97` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is evidence, so it
is not committed.

```sh
just bench benchmarks/graph-dsatur.toml > target/graph-dsatur.jsonl
```

| Instance | Nodes | Edges | Colours | Microseconds |
|---|---:|---:|---:|---:|
| `gnm-16-1.dimacs` | 16 | 64 | 5 | 103.500 |
| `k-tree-1000-8.dimacs` | 1,000 | 7,964 | 9 | 957.583 |
| `k-tree-20000-10.dimacs` | 20,000 | 199,945 | 11 | 20,995.375 |

All three runs finished with an optimal outcome and no contradiction: each colouring
used as many colours as the known chromatic number.

Largest-first, smallest-last and RLF are modes of the same solver, which tests cover and
no manifest measures. Every optimum is proven rather than taken from a heuristic: the
first entry's from the oracle, and the two k-trees' from their structure, because a
k-tree's largest cliques have k + 1 nodes and it is chordal, so it needs exactly k + 1
colours. The greedy clique finds such a clique, so a run proves those optima itself.

`just crosscheck` runs all four heuristics on the same instances and confirms with
NetworkX that each colouring is proper, uses the reported number of colours and at most
the maximum degree plus one, and that the clique is a clique. Counts depend on
tie-breaking, so it does not compare them with NetworkX's `greedy_color`.
