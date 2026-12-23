# Diameter

Maturity: preview. The module is `campion_network::diameter`, which is its final path, and
its id in run records and `algorithms.toml` is `network.diameter`. The facade reaches it
as `campion::network::diameter`, with the `network` feature, which is on by default.
Python reaches it as `campion.network.diameter`. C++ reaches it through
`campion::network::DiameterWorkspace`.

## What it does

The diameter of a graph is the largest distance from one node to another.

- `diameter::solve` takes a `distance::Instance` and returns a `Diameter`: `length`, the
  diameter, `witness`, two nodes whose distance from the first to the second is the
  diameter, and `certificate`, why no two nodes are farther apart.
- `diameter::DiameterWorkspace` solves like `solve`, and keeps its buffers between solves,
  so a warm workspace repeats a solve on an instance of the same kind, no larger, without
  allocating.
- `distance::Instance::check_diameter` confirms a `Diameter` without trusting the solve.

An empty graph gives `DiameterError::Empty`. A disconnected `Graph` gives
`DiameterError::Disconnected` and a `Digraph` that is not strongly connected
`DiameterError::NotStronglyConnected`, because some distance is infinite. A single node
has diameter 0, with itself twice as the witness.

## Graph semantics

`distance::Instance::undirected` and `distance::Instance::directed` take a `Graph` or a
`Digraph` without weights, and `weighted_undirected` and `weighted_directed` take a weight
per edge. Every graph is accepted, with self-loops and parallel edges, as in NetworkX:

- without weights a distance counts the edges of a shortest path in the simple graph
  underneath, `SimpleGraph` or `SimpleDigraph`, so a self-loop is ignored and parallel
  edges count once;
- with weights a distance is the least sum of weights along a path, so a self-loop never
  helps and the lightest of parallel edges serves.

An edge of a `Graph` runs both ways, and an edge of a `Digraph` from its source to its
target only. On a `Digraph` the diameter is the largest out-eccentricity: the largest
distance from any node to any other.

## Weights

Weights are `i64`, and the weighted constructors return a `distance::WeightError` for:

- a slice without one weight per edge, `WeightCount`;
- a weight of zero or below, `NonPositive`;
- `i64::MAX`, which is infinity for `Cost`, `Infinite`;
- weights large enough for a distance to saturate, `Overflow`, by the range rule of
  `campion_path_search::single_source`: with weights of at most W on n nodes, kW must stay
  below `i64::MAX`, where k is 4n rounded up to a power of two.

A self-loop's weight is checked like any other, though it is never part of a path.

## Range

Without weights a distance is below n, which is below 2^32. With weights the range rule
keeps every distance below kW / 2, below 2^62. Distances are `u64` in the library. The run
record's cost is an `i64`, and the diameter is narrowed by a checked conversion, so a value
that did not fit a finite `i64` would be an error rather than a wrapped value.

## The algorithms

Without weights each search is a breadth-first search over the simple graph, taking each
node's neighbours in ascending order. With weights it is Dijkstra's algorithm from
`campion-path-search`, `DijkstraWorkspace`, over the graph itself.

On a `Graph` the diameter comes from iFUB, the iterative fringe upper bound of Crescenzi,
Grossi, Habib, Lanzi and Marino (On computing the diameter of real-world undirected graphs,
Theoretical Computer Science 514, 2013), from a 4-Sweep start:

1. 4-Sweep searches from r1, the node with the most distinct neighbours, and of those the
   lowest id. From a1, the node farthest from r1, it searches to b1, the node farthest from
   a1, and takes r2, the middle of that path. From a2, the node farthest from r2, it
   searches to b2, and the centre u is the middle of the path from a2 to b2. The middle is
   the node on the path whose distance from its start is the largest not above half the
   path's length. Every eccentricity found raises the lower bound.
2. iFUB searches from u and scans its levels, the distinct distances from u, from the
   largest down. While the lower bound is below twice the level, it searches from every
   node of the level in ascending id order and logs each eccentricity. When the lower bound
   reaches twice the level, that level is the threshold, and the lower bound is the
   diameter: two nodes within the threshold of u are at most twice it apart, and every node
   beyond it has a logged eccentricity. With weights the levels are the distinct weighted
   distances, and the same triangle inequality holds.

A tie between farthest nodes goes to the lowest id, and the witness changes only on a
strictly larger eccentricity, so the result is a function of the input. The worst case is a
search from every node, O(nm) time without weights, but iFUB usually needs far fewer.

On a `Digraph` the triangle inequality bounds the distances from u but not those to it, so
the solve searches from every node, in ascending id order, and keeps the largest
eccentricity. There is no iFUB for digraphs here.

## The checker

The certificate on a `Graph` is `Certificate::Fringe`, a `BoundLog` with the centre, the
threshold and each logged node with its eccentricity, in the order iFUB searched them. On a
`Digraph` it is `Certificate::Exhaustive`. `Instance::check_diameter` shares only the
searches with the solve, and requires, in order:

1. every node the result names to be a node of the instance;
2. the witness pair exactly `length` apart, by one search from its first node;
3. for a bound log, an undirected instance, a centre that reaches every node, a threshold
   of at most half the length, and a log entry for every node beyond the threshold;
4. for a bound log, by one search from each logged node, exactly its logged eccentricity,
   at most the length;
5. for an exhaustive certificate, a search from every node that reaches every node within
   the length.

Each failure is a named `DiameterViolation`.

## The oracle

`campion_network::brute_force::DistanceMatrix::of` finds every distance of an instance by
the Floyd-Warshall algorithm, written from the definitions: it walks the input's edges
rather than the simple graph, ignores self-loops, takes the lightest of parallel edges and
gives each edge length 1 without weights. `DistanceMatrix::diameter` derives the diameter,
with the same typed errors. It takes O(n³) time and O(n²) space, so it serves small graphs
only. Its registry entry is `network.brute_force`, experimental.

## Command line

```sh
cargo run --release -p campion-cli -- network diameter crates/campion-network/tests/fixtures/cycle-with-pendant.txt
```

```text
status: Optimal
cost: 4
pair: 1 6
searches: 7
```

`campion network diameter` reads a DIMACS `p sp` file as a digraph, and a DIMACS `p edge`
file, a whitespace edge list, a Matrix Market coordinate file or a METIS graph as a graph.
Any of them may be compressed as `.gz`, `.xz` or `.zst`. A `p` line or a `%%MatrixMarket`
banner decides the layout, whatever the extension. Otherwise the extension does: `.txt`,
`.edges`, `.el` and `.tsv` are edge lists, `.graph` and `.metis` are METIS and `.mtx` is
Matrix Market, and any other extension is an error. `campion_graph::formats` documents the
layouts. An edge list's nodes are its ids in ascending order.

The `cost` line is the diameter, and the `pair` line the witness pair, two nodes counted
from zero, the distance running from the first to the second. The `searches` line counts
the breadth-first or Dijkstra searches the solve ran: on a graph four for 4-Sweep, one from
the centre and one from each node iFUB logged, and on a digraph one from every node. Here a
six-cycle with a pendant node 6 on node 4 has diameter 4, from node 1 to node 6, and iFUB
logged two nodes beyond its threshold, so it ran 7 searches. On so small a graph that is
as many as one from every node, but on the public graphs under
[Measured results](#measured-results) it is far below n.

Without `--weighted` the command counts edges and ignores each edge's weight. With it, it
uses the weights of a `p edge` file, where an edge without one weighs 1, a `p sp` file, a
METIS file, where a file without weights gives each edge 1, or a Matrix Market file of the
`integer` field. An edge list or a PACE file has no weights, so `--weighted` refuses it. A
weight of zero or below, an infinite weight (`9223372036854775807`) or weights out of range
print an error and exit with code 1:

```sh
cargo run --release -p campion-cli -- network diameter --weighted crates/campion-network/tests/fixtures/chorded-cycle.dimacs
```

```text
status: Optimal
cost: 7
pair: 0 3
searches: 4
```

This `p sp` file is a directed four-cycle with a chord, and with weights node 0 is 7 from
node 3, by way of nodes 1 and 2. Counting arcs instead, its diameter is 3, from node 1 to
node 0.

`--json` prints the run record instead of the summary, with `weighted` in the solver
configuration and a certificate of the `pair` and the number of `searches`, and `--help`
lists the exit codes. An instance that cannot be read, an empty graph, a disconnected
graph and a digraph that is not strongly connected print an error and exit with code 1.
The outcome is always optimal, and `statistics.nodes` is zero, because it does not count
search nodes.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`network` feature.

```rust
use campion_graph::{Digraph, Graph, NodeId};
use campion_network::diameter::{self, Certificate, DiameterWorkspace};
use campion_network::distance::Instance;

// A six-cycle with a pendant node 6 on node 4, a parallel edge and a self-loop.
let graph = Graph::from_edges(7, &[0, 1, 2, 3, 4, 5, 4, 0, 2], &[1, 2, 3, 4, 5, 0, 6, 1, 2])?;
let instance = Instance::undirected(&graph);

let found = diameter::solve(&instance)?;
assert_eq!(found.length, 4);
assert_eq!(found.witness, [NodeId::new(1), NodeId::new(6)]);
assert_eq!(instance.check_diameter(&found), Ok(()));

// With weights the lightest parallel edge serves. A workspace keeps its buffers, so a
// repeated solve allocates nothing.
let weights = [1, 1, 1, 1, 1, 1, 1, 9, 3];
let weighted = Instance::weighted_undirected(&graph, &weights)?;
let mut workspace = DiameterWorkspace::new();
assert_eq!(workspace.solve(&weighted)?.length, 4);

// A digraph is searched from every node.
let cycle = Digraph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
let found = diameter::solve(&Instance::directed(&cycle))?;
assert_eq!((found.length, found.certificate), (2, Certificate::Exhaustive));
```

## Python

`campion.network.diameter` takes a `campion.graph.Graph` or `Digraph` as it is, without
copying it, and optional `int64` weights, one per edge, and returns the `length` and the
`witness` pair, from the first node to the second:

```python
from campion import graph, network

# A six-cycle 0-1-2-3-4-5 with a pendant node 6 on node 4.
cycle = graph.Graph(7, [0, 1, 2, 3, 4, 5, 4], [1, 2, 3, 4, 5, 0, 6])

found = network.diameter(cycle)
print(found.length, found.witness)
print(network.diameter(cycle, [1, 1, 1, 1, 1, 1, 5]).length)
```

```text
4 (1, 6)
8
```

The bound log stays in Rust, so Python has no checker. A graph without nodes, one that is
not connected and a digraph that is not strongly connected raise `ValueError`, as does a
weight that Rust refuses. Weights of another dtype raise `TypeError`. The solve releases
the GIL.

### Parallel edges and self-loops in Python

`campion.network` keeps the three readings of a multigraph apart, as Rust does. The
distance measures take the cheapest parallel edge, through `distance::Instance`; PageRank,
eigenvector, Katz and HITS count every link, through `pagerank::Links`; and Louvain and
Leiden add up the weights, through `modularity::Instance`. One small graph with a parallel
edge and a self-loop shows all three:

```python
from campion import graph, network

# A path 0-1-2 whose edge 1-2 is doubled, with a self-loop on node 2.
multigraph = graph.Graph(3, [0, 1, 1, 2], [1, 2, 2, 2])
weights = [1, 4, 2, 3]

# Distances: the lighter of the two parallel edges, and no self-loop.
print(network.eccentricity(multigraph, weights).per_node)
# PageRank: every link counts, so node 2 scores above node 0, its equal on the path.
print(network.pagerank(multigraph).scores.round(3))
print(network.pagerank(graph.Graph(3, [0, 1], [1, 2])).scores.round(3))
# Modularity: the simple graph without weights, W = 2, and every weight added with
# them, W = 1 + 4 + 2 + 3 = 10. The scale is 4W² at resolution 1.
print(network.louvain(multigraph).scale, network.louvain(multigraph, weights).scale)
```

```text
[3 2 3]
[0.17  0.424 0.405]
[0.257 0.486 0.257]
16 400
```

With weights the lightest edge between 1 and 2, of weight 2, serves, so node 0 is 3 from
node 2. PageRank sends two shares of node 1's score to node 2 and gives node 2 a link back
to itself. Louvain's `scale` is q·4W², which shows the total weight W each reading takes.

## C++

`campion::network::DiameterWorkspace` takes a `campion::graph::Graph` or `Digraph` as it
is, without copying it, and optional `int64_t` weights, one per edge. Its `solve` returns
a `Diameter` with `length()` and `witness()`, a `NodePair` from `from` to `to`:

```cpp
#include <campion/graph/Graph.hpp>
#include <campion/network/Diameter.hpp>
#include <campion/network/DiameterWorkspace.hpp>
#include <campion/network/NodePair.hpp>

namespace graph = campion::graph;
namespace network = campion::network;

// A six-cycle 0-1-2-3-4-5 with a pendant node 6 on node 4.
const std::array<uint32_t, 7> sources{0, 1, 2, 3, 4, 5, 4};
const std::array<uint32_t, 7> targets{1, 2, 3, 4, 5, 0, 6};
const std::array<int64_t, 7> weights{1, 1, 1, 1, 1, 1, 5};

auto cycle = graph::Graph::create(7, sources, targets).ok().value();
auto workspace = network::DiameterWorkspace::create();
auto found = workspace->solve(*cycle, std::nullopt).ok().value();
// found->length() is 4, and found->witness() runs from node 1 to node 6.
auto weighted = workspace->solve(*cycle, weights).ok().value();
// weighted->length() is 8.
```

Every network measure in C++ has such a workspace. It keeps the Rust workspace's buffers
between solves, on graphs and digraphs alike, and each solve returns a new result that
owns its values, so a result outlives the next solve, the workspace and the graph. The
bound log stays in Rust, so C++ has no checker. A solve returns
`NetworkError::NoNodes` for a graph without nodes, `Disconnected` for a graph that is not
connected or a digraph that is not strongly connected, `WeightCount` for a weight span
without one weight per edge, `InvalidWeight` for a weight that is not positive or is
`campion::graph::INF`, and `Overflow` for weights so large that a distance could
overflow. `Panic` means Campion panicked, which is a bug. The solve runs until it
returns.

### Parallel edges and self-loops in C++

`campion::network` keeps the three readings of a multigraph apart, as Rust and Python do.
The same graph shows all three:

```cpp
#include <campion/graph/Graph.hpp>
#include <campion/network/Communities.hpp>
#include <campion/network/Eccentricities.hpp>
#include <campion/network/EccentricityWorkspace.hpp>
#include <campion/network/LouvainOptions.hpp>
#include <campion/network/LouvainWorkspace.hpp>
#include <campion/network/PageRank.hpp>
#include <campion/network/PageRankOptions.hpp>
#include <campion/network/PageRankWorkspace.hpp>

namespace graph = campion::graph;
namespace network = campion::network;

// A path 0-1-2 whose edge 1-2 is doubled, with a self-loop on node 2.
const std::array<uint32_t, 4> sources{0, 1, 1, 2};
const std::array<uint32_t, 4> targets{1, 2, 2, 2};
const std::array<int64_t, 4> weights{1, 4, 2, 3};
auto multigraph = graph::Graph::create(3, sources, targets).ok().value();

// Distances: the lighter of the two parallel edges, and no self-loop.
auto eccentricities = network::EccentricityWorkspace::create()->solve(*multigraph, weights).ok().value();
// eccentricities->per_node() is 3, 2, 3.

// PageRank: every link counts, so node 2 scores above node 0, its equal on the path.
auto ranked = network::PageRankWorkspace::create()
                  ->solve(*multigraph, network::PageRankOptions::defaults(), std::nullopt)
                  .ok()
                  .value();
// ranked->scores() is about 0.170, 0.424 and 0.405.

// Modularity at resolution 2: the simple graph without weights, and every weight added
// with them.
auto communities = network::LouvainWorkspace::create();
const network::LouvainOptions options{.resolution = {.numerator = 2, .denominator = 1}, .seed = 0};
auto simple = communities->solve(*multigraph, std::nullopt, options).ok().value();
// simple->labels() is 0, 1, 2, and simple->quality() is -3/4.
auto weighted = communities->solve(*multigraph, weights, options).ok().value();
// weighted->labels() is 0, 0, 1, and weighted->quality() is -16/25.
```

At resolution 2 the simple path splits into single nodes, with modularity
−2(1/16 + 4/16 + 1/16) = −3/4. With weights the total weight is 10, node 2's degree is
4 + 2 + 2·3 = 12, and its self-loop of weight 3 lies inside its community, so keeping
nodes 0 and 1 together scores 4/10 − 2((8/20)² + (12/20)²) = −16/25.

## Benchmarks

`benchmarks/network-diameter.toml` holds a dense random graph of 16 nodes, a ring of 800
cliques of five nodes and a series-parallel graph of 20,000 nodes, all connected, and
measures the default mode, without weights. `benchmarks/network-diameter-weighted.toml` sets
`options = { weighted = true }` on its entries: the dense graph with weights from 1 to 100,
the ring of cliques with its weights from 1 to 10, and two strongly connected grid digraphs
of 4 × 4 and 30 × 30 nodes, each arc weighing from 1 to 1000. One more entry runs the small
grid digraph without the option, counting arcs. In each manifest the diameters of graphs of
16 nodes come from the oracle, and the others are regression values, the solver's own
results, which the manifest test confirms with `Instance::check_diameter`. To run them:

```sh
just bench benchmarks/network-diameter.toml > target/network-diameter.jsonl
just bench benchmarks/network-diameter-weighted.toml > target/network-diameter-weighted.jsonl
```

`benchmarks/network-diameter-public.toml` runs iFUB on three public graphs from SNAP, which
`campion-bench` fetches into its cache and checks by sha256, and which are never committed:

- `ca-GrQc-largest-component.dimacs`, the largest connected component of the General
  Relativity collaboration network `ca-GrQc`;
- `ca-HepTh-largest-component.dimacs`, the largest connected component of the High Energy
  Physics Theory collaboration network `ca-HepTh`;
- `facebook_combined.txt.gz`, the combined Facebook ego networks, which are one component
  of 4,039 nodes, used whole.

Both collaboration networks are disconnected, and the diameter needs a connected graph, so
their entries use a `largest_component` source. It reads SNAP's whole edge list, keeps the
connected component with the most nodes, the one holding the lowest node id on a tie,
numbers its nodes from one in ascending id order, and writes its edges in input order as a
DIMACS `p edge` file, which the entry's sha256 pins. NetworkX's `connected_components`
finds the same components. The known diameters are NetworkX's on those files: 17, 18 and
8. SNAP's pages list 17 for `ca-HepTh`, but NetworkX and iFUB both find 18 on its largest
component. The manifest fetches, so no test runs it:

```sh
just bench benchmarks/network-diameter-public.toml > target/network-diameter-public.jsonl
```

`just crosscheck` compares each diameter with NetworkX's `diameter`, with `usebounds`, on
the simple graph of every graph instance of the three manifests, and on the digraph of
every `p sp` instance, with the lightest of parallel edges' weights where the entry is
weighted.

## Measured results

These figures come from `benchmarks/network-diameter.toml` and
`benchmarks/network-diameter-weighted.toml`, which have a 60-second time limit. They were
measured at commit `2176ef67` on an Apple M1 Max with 10 logical cores and 64 GiB of memory,
running macOS, with no contradiction of a known value. The time is that of the solve alone,
from one run of each entry. To reproduce them, run the commands under
[Benchmarks](#benchmarks) from a clean checkout. The output is evidence, so it is not
committed.

`network-diameter.toml`:

| Instance | Options | Diameter | Microseconds |
|---|---|---:|---:|
| `gnm-16-1.dimacs` | none | 3 | 38.667 |
| `ring-of-cliques-800x5-1.dimacs` | none | 594 | 133,209.708 |
| `series-parallel-20000-1.dimacs` | none | 86 | 15,018.209 |

`network-diameter-weighted.toml`:

| Instance | Options | Diameter | Microseconds |
|---|---|---:|---:|
| `gnm-16-1-weighted.dimacs` | weighted = true | 86 | 69.333 |
| `grid-digraph-4x4-1.dimacs` | none | 6 | 9.125 |
| `grid-digraph-4x4-1.dimacs` | weighted = true | 2469 | 35.958 |
| `ring-of-cliques-800x5-1.dimacs` | weighted = true | 2624 | 597,693.000 |
| `grid-digraph-30x30-1.dimacs` | weighted = true | 14994 | 75,509.459 |

### Public graphs

These figures come from `benchmarks/network-diameter-public.toml`, which has a 60-second
time limit. They were measured with the change that added this manifest, on top of
commit `261e875e`, built with rustc 1.98.1, on the same Apple M1 Max, in five
interleaved rounds of the public diameter, PageRank, Louvain and Leiden manifests. The
machine's one-minute load average was between 145 and 156, so they were measured under
load, and absolute times may be high. Every round gave the same diameter, witness and
number of searches, and none contradicted a known value. The time is that of the solve
alone, the median and the range over the five rounds. Edges count the simple graph's,
each collaboration once, and Searches/n is the number of searches over the nodes.

| Instance | Nodes | Edges | Diameter | Searches | Searches/n | Median µs | Range µs |
|---|---:|---:|---:|---:|---:|---:|---:|
| `ca-GrQc-largest-component.dimacs` | 4,158 | 13,422 | 17 | 29 | 0.0070 | 3,655.8 | 3,599.2–3,696.4 |
| `ca-HepTh-largest-component.dimacs` | 8,638 | 24,806 | 18 | 10 | 0.0012 | 3,223.2 | 3,169.9–4,362.0 |
| `facebook_combined.txt.gz` | 4,039 | 88,234 | 8 | 60 | 0.0149 | 11,135.8 | 11,036.2–11,158.0 |

iFUB ran at most 60 searches on these graphs, where a search from every node would run
thousands, so a solve costs a few dozen breadth-first searches.
