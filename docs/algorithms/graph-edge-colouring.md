# Edge colouring

Maturity: preview. The function is `campion_graph::edge_colouring::colour_edges`,
reached through the facade as `campion::graph::edge_colouring::colour_edges`, and its id in
run records is `graph.edge_colouring`. Python and C++ reach it as
`campion.graph.colour_edges` and `campion::graph::colour_edges`.

## What it does

An edge colouring gives each edge a colour so that no two edges of one colour share a node.
The edges of a node of largest degree Δ all need different colours, so every colouring has
at least Δ of them. `colour_edges` takes a `Graph` and chooses its method by the graph:

| Graph | Colours | Method |
|---|---|---|
| Bipartite, with or without parallel edges | exactly Δ, the fewest | alternating paths |
| Not bipartite, no parallel edges | Δ or Δ + 1 | Misra and Gries's algorithm |
| Not bipartite, with parallel edges | refused with `ParallelEdges` | none |

Kőnig's theorem says that Δ colours are enough for a bipartite graph, and Vizing's that
Δ + 1 are enough for a simple one. Vizing's bound fails with parallel edges: three nodes
with four edges between each two have Δ = 8 and need 12 colours. Deciding whether a simple
graph needs the extra colour is NP-complete, so a result of Δ + 1 colours may be one more
than the fewest.

It returns an `EdgeColouring`:

- `colours`, one per edge, numbered from zero, or `None` for a self-loop.
- `colour_count`, the number of colours, every one below it used.
- `maximum_degree`, which is Δ. A colouring with this many colours is optimal.

A self-loop is inert: it has no colour, adds nothing to a degree and does not make a graph
less bipartite.

## The algorithms

Both methods colour one edge at a time and keep the colouring proper.

On a bipartite graph, let `a` be a colour that the edge's first end lacks and `b` one that
its second end lacks. The path of edges coloured `a` and `b` that starts at the second end
cannot reach the first, because it would arrive there by an edge of colour `a`. Swapping the
two colours along it frees `a` at both ends. The alternative takes out one
Hopcroft-Karp matching per colour, and each must cover every node of largest degree, which
means padding the graph to a regular one first. Alternating paths need no such step and
handle parallel edges as they are.

Misra and Gries build a fan at one end of the edge: a list of its edges, the new one first,
in which each next edge has a colour that the leaf before it lacks. Swapping two colours
along one path from the centre frees a colour there that some leaf of the fan lacks too.
Each edge before that leaf then takes the colour of the next, which frees the leaf's own
edge for the shared colour.

For n nodes and m edges, a bipartite graph takes O(m(n + Δ)) time and any other
O(m(n + Δ²)), up to the hashing that finds a node's edge of a colour. The memory is
O(n + m).

## Ties

The edges are coloured in ascending order of their lower end, then their higher end, then
their id, and each step takes the lowest free colour. Permuting the input edges therefore
changes neither the colour count nor the colours of the edges between any two nodes.

## Checking a result

`edge_colouring::Instance` borrows a `Graph`, and `Instance::check_colouring` confirms that
every edge but a self-loop has a colour, that no two edges of one colour share a node, and
that the claimed count is the number of distinct colours. It rejects a claim with
`edge_colouring::Violation`. It reads the graph alone and shares nothing with the
algorithms.

`campion_graph::brute_force::chromatic_index` finds the fewest colours of a graph of at most
16 edges other than self-loops, as the chromatic number of its line graph. The tests compare
the two on small generated multigraphs.

## Command line

```sh
cargo run --release -p campion-cli -- graph edge-colouring crates/campion-graph/tests/fixtures/tiny-bipartite.dimacs
```

```text
status: Optimal
cost: 3
assignment: 0 2 0 -1 1
```

`campion graph edge-colouring` reads a DIMACS `p edge` file, a whitespace edge list, a
Matrix Market coordinate file or a METIS graph, which may be compressed as `.gz`, `.xz` or
`.zst`, with the layouts of [`campion graph triangles`](graph-triangles.md#command-line). It
ignores each edge's weight, so an infinite weight is an edge like any other. The `cost` line
is the number of colours. The `assignment` line gives each edge's colour in the file's
order, and -1 for a self-loop. Here the infinite edge closes a triangle and the fourth edge
is a self-loop.

The outcome is optimal when the colours are no more than Δ, as they are on every bipartite
graph, and otherwise feasible, with Δ as the record's `bound`. It is never infeasible.
`--json` prints the run record instead of the summary, and `--help` lists the exit codes. An
instance that cannot be read prints an error and exits with code 1, and so does a graph with
parallel edges that is not bipartite. `statistics.nodes` is zero, because it does not search.

An edge list that gives each edge from both ends, as many SNAP files do, reads as a graph
with each edge twice. The command refuses it if the graph is not bipartite, and otherwise
colours both copies, which takes twice as many colours.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its `graph`
feature.

```rust
use campion_graph::Graph;
use campion_graph::edge_colouring::{Instance, colour_edges};

// A triangle with a pendant node 3 on node 0.
let graph = Graph::from_edges(4, &[0, 1, 2, 0], &[1, 2, 0, 3])?;

let found = colour_edges(&graph)?;
assert_eq!(found.colours, [Some(2), Some(0), Some(1), Some(0)]);
assert_eq!((found.colour_count, found.maximum_degree), (3, 3));

let instance = Instance::new(&graph);
assert_eq!(instance.check_colouring(&found.colours, found.colour_count), Ok(()));
```

## Python

`campion.graph.colour_edges` returns the colouring of `colour_edges`. This is the instance of
the Rust example:

```python
from campion import graph

# A triangle with a pendant node 3 on node 0.
triangle = graph.Graph(4, [0, 1, 2, 0], [1, 2, 0, 3])
found = graph.colour_edges(triangle)
print(found.colours, found.colour_count, found.maximum_degree)

# A second edge between nodes 0 and 1.
try:
    graph.colour_edges(graph.Graph(3, [0, 1, 2, 1], [1, 2, 0, 0]))
except graph.ParallelEdgesError as error:
    print(error)
```

```text
[2 0 1 0] 3 3
edges 0 and 3 are parallel, and the graph is not bipartite
```

It returns an `EdgeColouring`, whose `colours` are a read-only `int64` array with -1 for a
self-loop, where Rust has `None`. As in Rust, the colouring is optimal if `colour_count`
equals `maximum_degree`, and otherwise may have one colour more than the fewest. The results
match Rust's exactly. A graph with parallel edges that is not bipartite raises
`ParallelEdgesError`, a `ValueError` whose message names two parallel edges by id. Python has
no checker, so to check a result, use the Rust one. A `Digraph` raises `TypeError`. The solve
releases the GIL and runs to completion, so Ctrl-C has no effect until it returns.

## C++

`campion::graph::colour_edges` takes a `Graph` and returns an `EdgeColouring`. This is the
instance of the Rust example:

```cpp
#include <campion/graph/EdgeColouring.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

// A triangle with a pendant node 3 on node 0.
const std::array<uint32_t, 4> sources{0, 1, 2, 0};
const std::array<uint32_t, 4> targets{1, 2, 0, 3};

auto triangle = graph::Graph::create(4, sources, targets).ok().value();
auto found = graph::colour_edges(*triangle).ok().value();
// found->colours() is 2, 0, 1, 0, and found->colour_count() and
// found->maximum_degree() are both 3, so the colouring is optimal.
```

`colours()` holds an `int64_t` per edge, in the order of the input edges, with -1 for a
self-loop where Rust gives `None`. The span lives as long as the result. As in Rust, the
colouring is proven optimal when `colour_count()` equals `maximum_degree()`, and otherwise
uses one colour more, which may or may not be the fewest. The results match Rust's exactly.
C++ has no checker, so to check a result, use the Rust one.

A graph with parallel edges that is not bipartite returns
`EdgeColouringError::ParallelEdges`, which does not name the two edges as Rust's error does.
`EdgeColouringError::Panic` means that Campion panicked, which is a bug. Only an undirected
`Graph` is accepted, and `Graph::create` refuses its input with the `GraphError` values that
[Kruskal's page](graph-kruskal.md#c) lists. The solve runs to completion.

## Benchmarks

`benchmarks/graph-edge-colouring.toml` holds eight generated graphs: the complete graph of
five nodes, which needs Δ + 1 colours, a random graph of 10 nodes, four random bipartite
graphs of up to 150,000 edges, and two random graphs that are not bipartite, of 8,000
edges on 200 and on 1,000 nodes. The optima of the first two come from the oracle, and those of the bipartite
graphs are their maximum degrees. The last two have regression values, the solver's own
results. The manifest's test checks every certificate and optimum, and `just crosscheck`
confirms with NetworkX's degrees that each colouring is proper and within its bound.

The figures below come from that manifest, which has a 60-second time limit. They were
measured at commit `7b122014`, with rustc 1.98.1, on an Apple M1 Max with 10 logical cores
and 64 GiB of memory, running macOS. They were measured under load: other work kept the load
average between 140 and 146, so an idle machine may give shorter and less scattered
times. Each time is that of the solve alone, as the median and the range of three runs. To
reproduce them, run this from a clean checkout. The output is evidence, so it is not
committed.

```sh
just bench benchmarks/graph-edge-colouring.toml > target/graph-edge-colouring.jsonl
```

| Instance | Nodes | Edges | Δ | Colours | Median microseconds | Range |
|---|---:|---:|---:|---:|---:|---:|
| `complete-5.dimacs` | 5 | 10 | 4 | 5 | 111 | 89 to 113 |
| `gnm-10-1.dimacs` | 10 | 16 | 6 | 6 | 17 | 16 to 18 |
| `bipartite-8-1.dimacs` | 16 | 20 | 4 | 4 | 18 | 17 to 20 |
| `bipartite-1000-1.dimacs` | 2,000 | 4,000 | 14 | 14 | 2,814 | 2,739 to 12,947 |
| `bipartite-200-1.dimacs` | 400 | 20,000 | 123 | 123 | 199,694 | 83,951 to 243,845 |
| `bipartite-50000-1.dimacs` | 100,000 | 150,000 | 13 | 13 | 837,418 | 646,862 to 861,362 |
| `gnm-200-1.dimacs` | 200 | 8,000 | 98 | 99 | 39,830 | 21,570 to 97,916 |
| `gnm-1000-1.dimacs` | 1,000 | 8,000 | 33 | 34 | 17,202 | 10,572 to 179,113 |

All 24 runs gave the recorded number of colours, and none reported a contradiction or a
changed regression value. The five instances coloured with Δ colours are optimal. The other
three took Δ + 1 colours and are recorded as feasible.

## References

- J. Misra and D. Gries, A constructive proof of Vizing's theorem, Information Processing
  Letters 41(3), 1992.
- D. Kőnig, Über Graphen und ihre Anwendung auf Determinantentheorie und Mengenlehre,
  Mathematische Annalen 77, 1916.
- V. G. Vizing, On an estimate of the chromatic class of a p-graph, Diskretnyi Analiz 3,
  1964.
