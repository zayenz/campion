# Eccentricities, radius, centre and periphery

Maturity: preview. The module is `campion_network::eccentricity`, which is its final path,
and its id in run records and `algorithms.toml` is `network.eccentricity`. The facade
reaches it as `campion::network::eccentricity`, with the `network` feature, which is on by
default. Python reaches it as `campion.network.eccentricity`. C++ reaches it through
`campion::network::EccentricityWorkspace`.

## What it does

A node's eccentricity is its largest distance to another node. The radius is the smallest
eccentricity, the diameter the largest, the centre the nodes whose eccentricity is the
radius, and the periphery the nodes whose eccentricity is the diameter.

- `eccentricity::solve` takes a `distance::Instance` and returns `Eccentricities`. Its
  `as_slice` gives each node's eccentricity, indexed by node id, and `of` one node's.
  `radius` and `diameter` give the extremes, and `centre` and `periphery` the nodes, in
  ascending id order. `sources` gives the nodes the solve searched from, in order.
- `distance::Instance::check_eccentricities` confirms `Eccentricities` without trusting
  the solve, as [the checker](#the-checker) describes.
- `eccentricity::EccentricityWorkspace` solves like `solve`, and keeps its buffers between
  solves, so a warm workspace repeats a solve on an instance of the same kind, no larger,
  without allocating.

A disconnected `Graph` gives `EccentricityError::Disconnected` and a `Digraph` that is not
strongly connected `EccentricityError::NotStronglyConnected`, because some eccentricity is
infinite. An empty graph has no eccentricities: `solve` succeeds, the centre and the
periphery are empty, and `radius` and `diameter` return the error `EmptyGraph`. A single
node has eccentricity 0.

The tests compare every eccentricity with the Floyd-Warshall oracle on small graphs, and
the largest with the iFUB diameter of `diameter::solve`, which `Instance::check_diameter`
confirms.

## Graph semantics

Distances are those of [the diameter](network-diameter.md#graph-semantics): every graph is
accepted, with self-loops and parallel edges. Without weights a distance counts the edges
of a shortest path in the simple graph, so a self-loop is ignored and parallel edges count
once. With weights it is the least sum of weights along a path, so a self-loop never helps
and the lightest of parallel edges serves. Weights are checked as
[the diameter page](network-diameter.md#weights) describes, and a refused weight is a
`distance::WeightError`.

An edge of a `Graph` runs both ways, and an edge of a `Digraph` from its source to its
target only. On a `Digraph` a node's eccentricity is its out-eccentricity, its largest
distance to another node, as in NetworkX.

## Range

Without weights a distance is below n, which is below 2^32. With weights the range rule
keeps every distance below 2^62. Eccentricities are `u64` in the library. The run record's
cost is the diameter, narrowed to `i64` by a checked conversion, so a value that did not
fit a finite `i64` would be an error rather than a wrapped value.

## The algorithms

Without weights each search is a breadth-first search over the simple graph. With weights
it is Dijkstra's algorithm from `campion-path-search`, `DijkstraWorkspace`, over the graph
itself.

On a `Graph` the eccentricities come from the bounding of Takes and Kosters (Computing the
eccentricity distribution of large graphs, Algorithms 6(1), 2013), in the form of
NetworkX's `extrema_bounding`. Every node starts with the bounds 0 and infinity, and is a
candidate while they differ. A search from a node v with eccentricity e(v) tightens the
bounds of every candidate w by the triangle inequality, which holds with weights too:

- e(w) is at least max(d(v, w), e(v) − d(v, w));
- e(w) is at most e(v) + d(v, w).

A search settles its own source, so each search removes one candidate at least, and the
solve ends when none is left. The first search starts from the node with the most distinct
neighbours, and of those the lowest id. The searches then alternate between the candidate
with the largest upper bound and the candidate with the smallest lower bound, a tie going
to the most distinct neighbours and then to the lowest id, so the searches are a function
of the input. The worst case is a search from every node, O(nm) time without weights. On
real-world graphs, whose eccentricities spread widely, the bounds usually settle most nodes
after a few searches; on random graphs, whose eccentricities are nearly equal, and on long
thin graphs such as a ring of cliques, they settle few.

On a `Digraph` the triangle inequality bounds the distances from v but not those to it, so
the solve searches from every node, in ascending id order.

## The checker

`Eccentricities::sources` lists the nodes the solve searched from: on a `Graph` the
sources of the bounding, and on a `Digraph` every node. `Instance::check_eccentricities`
confirms the result with its own searches. On a `Graph` it searches from each source,
tightens every node's bounds by the triangle inequality above in a loop of its own, and
then searches from every node whose bounds still differ, so that every bound ends exact.
On a `Digraph` it searches from every node. It then requires each claimed eccentricity to
equal the exact one, and a search that misses a node is a violation, since some
eccentricity is then infinite.

The check shares only the single-source search with the solve. The sources only decide
where its searches start: a wrong or short list costs it extra searches, but cannot make
a wrong eccentricity pass. `Eccentricities::new` builds a result from elsewhere for it to
confirm.

## The oracle

`campion_network::brute_force::DistanceMatrix::eccentricities` takes the largest entry of
each row of the Floyd-Warshall distance matrix, with the same typed errors. It takes O(n³)
time and O(n²) space, so it serves small graphs only. Its registry entry is
`network.brute_force`, experimental.

## Command line

```sh
cargo run --release -p campion-cli -- network eccentricity crates/campion-network/tests/fixtures/cycle-with-pendant.txt
```

```text
status: Optimal
cost: 4
assignment: 3 4 3 3 3 3 4
```

`campion network eccentricity` reads its file as `campion network diameter` does: a DIMACS
`p sp` file as a digraph, and a DIMACS `p edge` file, a whitespace edge list, a Matrix
Market coordinate file or a METIS graph as a graph, any of them possibly compressed as
`.gz`, `.xz` or `.zst`.

The `cost` line is the diameter, and the `assignment` line each node's eccentricity, counted
from zero. Here a six-cycle with a pendant node 6 on node 4 has radius 3, with centre 0, 2,
3, 4 and 5, and diameter 4, with periphery 1 and 6.

Without `--weighted` the command counts edges and ignores each edge's weight. With it, it
uses the weights of a `p edge`, `p sp`, METIS or `integer` Matrix Market file, as
`campion network diameter --weighted` does, and refuses an edge list or a PACE file:

```sh
cargo run --release -p campion-cli -- network eccentricity --weighted crates/campion-network/tests/fixtures/multigraph-path.dimacs
```

```text
status: Optimal
cost: 9
assignment: 9 6 7 9
```

This path of four nodes has a parallel edge of weight 4 beside its middle edge of weight 10,
so the lighter one serves.

`--json` prints the run record instead of the summary, with `weighted` in the solver
configuration, and `--help` lists the exit codes. An instance that cannot be read, an empty
graph, which has no diameter for the cost, a disconnected graph, a digraph that is not
strongly connected and a refused weight print an error and exit with code 1. The outcome is
always optimal, and `statistics.nodes` is zero, because it does not count search nodes.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`network` feature.

```rust
use campion_graph::{Digraph, Graph, NodeId};
use campion_network::distance::Instance;
use campion_network::eccentricity::{self, EccentricityWorkspace};

// A six-cycle with a pendant node 6 on node 4, a parallel edge and a self-loop.
let graph = Graph::from_edges(7, &[0, 1, 2, 3, 4, 5, 4, 0, 2], &[1, 2, 3, 4, 5, 0, 6, 1, 2])?;

let found = eccentricity::solve(&Instance::undirected(&graph))?;
assert_eq!(found.as_slice(), [3, 4, 3, 3, 3, 3, 4]);
assert_eq!((found.radius()?, found.diameter()?), (3, 4));
assert_eq!(found.periphery().collect::<Vec<_>>(), [NodeId::new(1), NodeId::new(6)]);
assert_eq!(Instance::undirected(&graph).check_eccentricities(&found), Ok(()));

// With weights the lightest parallel edge serves. A workspace keeps its buffers, so a
// repeated solve allocates nothing.
let weights = [1, 1, 1, 1, 1, 1, 1, 9, 3];
let weighted = Instance::weighted_undirected(&graph, &weights)?;
let mut workspace = EccentricityWorkspace::new();
assert_eq!(workspace.solve(&weighted)?.of(NodeId::new(6)), 4);

// A digraph is searched from every node, and takes out-eccentricities.
let cycle = Digraph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
let found = eccentricity::solve(&Instance::directed(&cycle))?;
assert_eq!(found.as_slice(), [2, 2, 2]);
```

## Python

`campion.network.eccentricity` takes a `campion.graph.Graph` or `Digraph` and optional
`int64` weights, as `campion.network.diameter` does, and returns `per_node`, `radius`,
`diameter`, `centre` and `periphery`. This is the graph of the Rust example:

```python
from campion import graph, network

# A path of four nodes with a triangle hanging off node 2.
path = graph.Graph(5, [0, 1, 2, 2, 3], [1, 2, 3, 4, 4])

found = network.eccentricity(path)
print(found.per_node, found.radius, found.diameter)
print(found.centre, found.periphery)
```

```text
[3 2 2 3 3] 2 3
[1 2] [0 3 4]
```

The arrays are read-only `int64` arrays. A graph without nodes gives empty arrays, with
`radius` and `diameter` set to `None`. A graph that is not connected and a digraph that is
not strongly connected raise `ValueError`, and weights as for
[the diameter](network-diameter.md#python). The solve releases the GIL.

## C++

`campion::network::EccentricityWorkspace` takes what `DiameterWorkspace` takes, and its
`solve` returns `Eccentricities`: `per_node()`, `radius()`, `diameter()`, `centre()` and
`periphery()`. This is the graph of the Rust example:

```cpp
#include <campion/graph/Graph.hpp>
#include <campion/network/Eccentricities.hpp>
#include <campion/network/EccentricityWorkspace.hpp>

namespace graph = campion::graph;
namespace network = campion::network;

// A path of four nodes with a triangle hanging off node 2.
const std::array<uint32_t, 5> sources{0, 1, 2, 2, 3};
const std::array<uint32_t, 5> targets{1, 2, 3, 4, 4};

auto path = graph::Graph::create(5, sources, targets).ok().value();
auto found = network::EccentricityWorkspace::create()->solve(*path, std::nullopt).ok().value();
// found->per_node() is 3, 2, 2, 3, 3, with radius() 2 and diameter() 3.
// found->centre() is 1, 2, and found->periphery() is 0, 3, 4.
```

`per_node()` is a `uint64_t` span, and `centre()` and `periphery()` are `uint32_t` spans
in ascending order. A graph without nodes gives empty spans, with `radius()` and
`diameter()` empty optionals. A solve returns `NetworkError::Disconnected` for a graph
that is not connected or a digraph that is not strongly connected, and errors for weights
as [the diameter](network-diameter.md#c) does.

## Benchmarks

`benchmarks/network-eccentricity.toml` selects weighted mode per entry with `options = {
weighted = true }`. It holds the dense random graph of 16 nodes, with and without weights
from 1 to 100; a random graph of 1,000 nodes and 8,000 edges, with and without weights from
1 to 100; a ring of 200 cliques of five nodes, with and without its weights from 1 to 10;
and strongly connected grid digraphs of 4 × 4 nodes, with and without weights, and of 30 ×
30 nodes with weights, each arc weighing from 1 to 1000. Every known optimum is the
diameter: from the oracle for the entries of 16 nodes, whose every eccentricity the manifest
test compares with it, and otherwise from iFUB, which the manifest test compares with the
largest eccentricity. The manifest test also checks every result with
`Instance::check_eccentricities`. To run them:

```sh
just bench benchmarks/network-eccentricity.toml > target/network-eccentricity.jsonl
```

`just crosscheck` compares every eccentricity with NetworkX's `eccentricity` on the simple
graph of every graph instance and on the digraph of every `p sp` instance, with the
lightest of parallel edges' weights where the entry is weighted.

## Measured results

These figures come from `benchmarks/network-eccentricity.toml`, which has a 60-second time
limit. They were measured at commit `2176ef67` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with no contradiction of a known value. The time is that of
the solve alone, from one run of each entry. To reproduce them, run the commands under
[Benchmarks](#benchmarks) from a clean checkout. The output is evidence, so it is not
committed.

| Instance | Options | Diameter | Microseconds |
|---|---|---:|---:|
| `gnm-16-1.dimacs` | none | 3 | 61.416 |
| `gnm-16-1-weighted.dimacs` | weighted = true | 86 | 45.416 |
| `grid-digraph-4x4-1.dimacs` | none | 6 | 9.584 |
| `grid-digraph-4x4-1.dimacs` | weighted = true | 2469 | 37.625 |
| `gnm-1000-1.dimacs` | none | 5 | 33,982.958 |
| `gnm-1000-1-weighted.dimacs` | weighted = true | 134 | 157,217.833 |
| `ring-of-cliques-200x5-1.dimacs` | none | 148 | 13,425.042 |
| `ring-of-cliques-200x5-1.dimacs` | weighted = true | 672 | 56,298.042 |
| `grid-digraph-30x30-1.dimacs` | weighted = true | 14994 | 74,776.459 |
