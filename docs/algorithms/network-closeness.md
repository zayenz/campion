# Closeness and harmonic closeness

Maturity: preview. The module is `campion_network::closeness`, which is its final path,
and its id in run records and `algorithms.toml` is `network.closeness`. The facade reaches
it as `campion::network::closeness`, with the `network` feature, which is on by default.
Python reaches it as `campion.network.closeness`. C++ reaches it through
`campion::network::ClosenessWorkspace`.

## What it does

Both measures of a node v take the distances d(u, v) to v from the other nodes u that
reach it, as NetworkX does.

- The closeness of v, with the Wasserman-Faust correction for the nodes that do not reach
  it, is ((r − 1) / (n − 1)) · ((r − 1) / S), where n is the number of nodes, r the number
  that reach v, v included, and S the sum of their distances to v. It is 0 when no other
  node reaches v. On a connected graph it is (n − 1) / S, the plain closeness. This is
  NetworkX's `closeness_centrality` with its default `wf_improved=True`.
- The harmonic closeness of v is the sum of 1 / d(u, v), NetworkX's
  `harmonic_centrality`.

`closeness::solve` takes a `distance::Instance` and returns `Closeness`, both measures at
once:

- `as_slice` gives each node's closeness as an exact `campion_graph::Ratio`, indexed by
  node id, and `of` one node's; `Ratio::to_f64` gives the `f64` convenience;
- `harmonic` gives each node's harmonic closeness as an `f64`;
- `distance_total` gives the exact sum of every finite distance d(u, v) over ordered pairs
  u ≠ v, as a `u128`, so an undirected pair counts twice.

`distance::Instance::check_closeness` compares a `Closeness` with a slower recomputation,
as [the check](#the-check) describes, and `Closeness::new` builds a result from elsewhere
for it to compare.

`closeness::ClosenessWorkspace` solves like `solve`, and keeps its buffers between solves,
so a warm workspace repeats a solve on an instance of the same kind, no larger, without
allocating.

Any graph is accepted, connected or not, so the solve cannot fail. An empty graph gives
empty results and a distance total of 0, and a graph of one node gives closeness 0.

The tests compare the closeness exactly with the Floyd-Warshall oracle, and the harmonic
closeness with an exact rational oracle within its rounding bound, on small graphs.

## Graph semantics

Distances are those of [the diameter](network-diameter.md#graph-semantics): every graph is
accepted, with self-loops and parallel edges. Without weights a distance counts the edges
of a shortest path in the simple graph, so a self-loop is ignored and parallel edges count
once. With weights it is the least sum of weights along a path, so a self-loop never helps
and the lightest of parallel edges serves. Weights must be strictly positive, finite
integers, checked as [the diameter page](network-diameter.md#weights) describes; a zero,
negative or infinite weight is a `distance::WeightError` when the instance is made.

An edge of a `Graph` runs both ways, and an edge of a `Digraph` from its source to its
target only. On a `Digraph` both measures take incoming distances, the distances to v, as
NetworkX's defaults do.

## Exactness and range

Without weights a distance is below n, which is below 2^32. With weights the range rule
keeps every distance below 2^62. So S is below 2^94, S · (n − 1) below 2^126, and every
distance total below 2^126: the closeness's parts fit the `i128` of a `Ratio`, and the
total a `u128`, so neither can overflow.

An exact harmonic closeness could need a denominator as large as the least common multiple
of every distance, so it is an `f64`, as the brief accepts. Each node's sum runs over the
sources in ascending id order, so it is a function of the input. Each term rounds twice,
converting d(u, v) to `f64` and dividing, and each of up to n − 1 additions of positive
terms rounds once, so the relative error is below n · 2^−52.

The run record's cost is the distance total, narrowed to `i64` by a checked conversion, so
a total that did not fit a finite `i64` would be an error rather than a wrapped value. The
full total stays in the library result.

## The algorithm

The solve searches from every node u in ascending id order, breadth first over the simple
graph without weights, or by Dijkstra's algorithm from `campion-path-search`,
`DijkstraWorkspace`, with them. It adds each finite distance d(u, v) to v's distance sum,
its count of reaching nodes and its harmonic sum. That gives every node's incoming
distances without reversing a digraph. It takes O(nm) time without weights and
O(n(m + n log n)) with them, and O(n + m) space.

## The check

No small certificate proves a closeness, since the result does not show every distance it
comes from, and keeping every source's search in the workspace would cost O(nm) memory.
`Instance::check_closeness` instead recomputes every value from the Floyd-Warshall
distances of `brute_force::DistanceMatrix`, which share nothing with the solve's searches.
It requires one closeness and one harmonic closeness per node, each closeness equal to the
recomputed exact value, each harmonic closeness within a relative n · 2^−50 of the
recomputed one, which covers the rounding of both, and the distance total equal to the
recomputed one. A pass means that the two computations agree, not that a certificate
holds. It takes O(n³) time and O(n²) space, so it suits small and medium graphs and tests.

## The oracle

`campion_network::brute_force::DistanceMatrix::closeness` computes each node's closeness
from the column of the Floyd-Warshall distance matrix that holds the distances to it, and
`DistanceMatrix::harmonic_closeness` its harmonic closeness as an exact `Ratio`, or `None`
when a sum's denominator does not fit an `i128`. They take O(n³) time and O(n²) space, so
they serve small graphs only. Their registry entry is `network.brute_force`, experimental.

## Command line

```sh
cargo run --release -p campion-cli -- network closeness crates/campion-network/tests/fixtures/cycle-with-pendant.txt
```

```text
status: Feasible
summary: 84
scores: 0.5 0.46153846153846156 0.5 0.5454545454545454 0.6 0.5454545454545454 0.4
exact: 1/2 6/13 1/2 6/11 3/5 6/11 2/5
```

`campion network closeness` reads its file as `campion network diameter` does: a DIMACS
`p sp` file as a digraph, and a DIMACS `p edge` file, a whitespace edge list, a Matrix
Market coordinate file or a METIS graph as a graph, any of them possibly compressed as
`.gz`, `.xz` or `.zst`.

The `summary` line is the distance total, the `scores` line each node's closeness as an
`f64`, counted from zero, and the `exact` line each exact value. Here node 4 of a six-cycle
with a pendant node 6 on node 4 is 1, 1, 1, 2, 2 and 3 from the others, so its closeness is
6 / 10.

`--harmonic` prints the harmonic closeness instead, with no `exact` line. On this directed
four-cycle with a chord, node 2 is reached from nodes 0, 1 and 3 at distances 1, 1 and 2:

```sh
cargo run --release -p campion-cli -- network closeness --harmonic crates/campion-network/tests/fixtures/chorded-cycle.dimacs
```

```text
status: Feasible
summary: 21
scores: 1.8333333333333333 1.8333333333333333 2.5 2
```

Without `--weighted` the command counts edges and ignores each edge's weight. With it, it
uses the weights of a `p edge`, `p sp`, METIS or `integer` Matrix Market file, as
`campion network diameter --weighted` does, and refuses an edge list or a PACE file:

```sh
cargo run --release -p campion-cli -- network closeness --weighted crates/campion-network/tests/fixtures/multigraph-path.dimacs
```

```text
status: Feasible
summary: 62
scores: 0.15789473684210525 0.23076923076923078 0.23076923076923078 0.17647058823529413
exact: 3/19 3/13 3/13 3/17
```

`--json` prints the run record instead of the summary, with `weighted` and `harmonic` in
the solver configuration. Its certificate holds a `variant`, `closeness` or `harmonic`,
the `scores` and, for closeness, the `exact` values as strings. `--help` lists the exit
codes. An instance that cannot be read, a refused weight and a distance total that does
not fit a finite `i64` print an error and exit with code 1. The distance total is a
summary, so the status is always feasible, without a bound, and `statistics.nodes` is
zero, because it does not count search nodes.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`network` feature.

```rust
use campion_graph::{Digraph, Graph, NodeId, Ratio};
use campion_network::closeness::{self, ClosenessWorkspace};
use campion_network::distance::Instance;

// A path 0-1-2 and a node 3 on its own, with a parallel edge and a self-loop.
let graph = Graph::from_edges(4, &[0, 1, 1, 2], &[1, 2, 0, 2])?;

let found = closeness::solve(&Instance::undirected(&graph));
// Node 1 is 1 from each of the two nodes that reach it, out of three others.
assert_eq!(found.of(NodeId::new(1)), Ratio::new(2, 3).unwrap());
assert_eq!(found.of(NodeId::new(3)), Ratio::from_integer(0));
assert_eq!(found.harmonic(), [1.5, 2.0, 1.5, 0.0]);
assert_eq!(found.distance_total(), 8);

// With weights the lightest parallel edge serves. A workspace keeps its buffers, so a
// repeated solve allocates nothing.
let weights = [5, 1, 2, 1];
let weighted = Instance::weighted_undirected(&graph, &weights)?;
let mut workspace = ClosenessWorkspace::new();
assert_eq!(workspace.solve(&weighted).of(NodeId::new(0)), Ratio::new(4, 3 * 5).unwrap());

// A digraph takes incoming distances: nothing reaches node 0 of a directed path.
let path = Digraph::from_edges(3, &[0, 1], &[1, 2])?;
let found = closeness::solve(&Instance::directed(&path));
assert_eq!(found.of(NodeId::new(0)), Ratio::from_integer(0));
assert_eq!(found.harmonic(), [0.0, 1.0, 1.5]);
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Python

`campion.network.closeness` takes a `campion.graph.Graph` or `Digraph` and optional
`int64` weights, as `campion.network.diameter` does. `per_node` holds each node's
closeness as an exact `fractions.Fraction`, equal to Rust's `Ratio`, since a Python
integer has no fixed width. `harmonic` is a read-only `float64` array, and
`distance_total` an `int`:

```python
from campion import graph, network

# A path 0-1-2 and a node 3 on its own.
path = graph.Graph(4, [0, 1], [1, 2])

found = network.closeness(path)
print(found.per_node)
print(found.harmonic, found.distance_total)
```

```text
(Fraction(4, 9), Fraction(2, 3), Fraction(4, 9), Fraction(0, 1))
[1.5 2.  1.5 0. ] 8
```

Weights raise errors as for [the diameter](network-diameter.md#python). The solve releases
the GIL.

## C++

`campion::network::ClosenessWorkspace` takes what `DiameterWorkspace` takes, and its
`solve` returns `Closeness`. Node `v`'s closeness is `numerators()[v]` over
`denominators()[v]`, in lowest terms and equal to Rust's `Ratio`. `harmonic()` is a
`double` span, and `distance_total()` a `uint64_t`, or an empty optional if the total
exceeds `uint64_t`:

```cpp
#include <campion/graph/Graph.hpp>
#include <campion/network/Closeness.hpp>
#include <campion/network/ClosenessWorkspace.hpp>

namespace graph = campion::graph;
namespace network = campion::network;

// A path 0-1-2 and a node 3 on its own.
const std::array<uint32_t, 2> sources{0, 1};
const std::array<uint32_t, 2> targets{1, 2};

auto path = graph::Graph::create(4, sources, targets).ok().value();
auto found = network::ClosenessWorkspace::create()->solve(*path, std::nullopt).ok().value();
// found->numerators() is 4, 2, 4, 0 and found->denominators() is 9, 3, 9, 1.
// found->harmonic() is 1.5, 2, 1.5, 0, and *found->distance_total() is 8.
```

Rust's parts are `i128`. A part that does not fit an `int64_t` makes the solve return
`NetworkError::OutOfRange` rather than a narrowed value: on a path of 16 nodes whose edges
weigh 2^57 − 1, node 1's closeness is 15 over 106 times the weight, above 2^63. Weights
give errors as for [the diameter](network-diameter.md#c).

## Benchmarks

`benchmarks/network-closeness.toml` selects weighted mode per entry with `weighted = true`
and the harmonic variant with `harmonic = true` in its options. It holds the dense random
graph of 16 nodes, with and without weights from 1 to 100; a 4 × 4 and a 30 × 30 strongly
connected grid digraph, each arc weighing from 1 to 1000; a directed random graph of 40
nodes and 80 arcs, which is not strongly connected; a random graph of 200 nodes and 150
edges, with weights from 1 to 20, which is not connected; and a random graph of 1,000 nodes
and 8,000 edges, with and without weights from 1 to 100. Every known value is a regression
value, the solver's own distance total. The manifest test compares every certificate with
the library, and the entries of at most 40 nodes with the oracle. To run them:

```sh
just bench benchmarks/network-closeness.toml > target/network-closeness.jsonl
```

`just crosscheck` compares every score with NetworkX's `closeness_centrality` or
`harmonic_centrality` within a relative 1e-9, and every distance total exactly with the sum
of NetworkX's shortest path lengths, on the simple graph of every graph instance and on the
digraph of every `p sp` instance, with the lightest of parallel edges' weights where the
entry is weighted.

## Measured results

These figures come from `benchmarks/network-closeness.toml`, which has a 60-second time
limit. They were measured at commit `2176ef67` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with no contradiction of a known value. The time is that of
the solve alone, from one run of each entry. To reproduce them, run the commands under
[Benchmarks](#benchmarks) from a clean checkout. The output is evidence, so it is not
committed.

| Instance | Options | Distance total | Microseconds |
|---|---|---:|---:|
| `gnm-16-1.dimacs` | none | 356 | 99.042 |
| `gnm-16-1.dimacs` | harmonic = true | 356 | 11.042 |
| `gnm-16-1-weighted.dimacs` | weighted = true | 10712 | 50.041 |
| `gnm-16-1-weighted.dimacs` | harmonic = true, weighted = true | 10712 | 28.333 |
| `grid-digraph-4x4-1.dimacs` | weighted = true | 262229 | 37.834 |
| `grid-digraph-4x4-1.dimacs` | harmonic = true, weighted = true | 262229 | 17.708 |
| `directed-gnm-40-1.dimacs` | none | 2962 | 33.417 |
| `directed-gnm-40-1.dimacs` | harmonic = true | 2962 | 21.416 |
| `gnm-200-1-weighted.dimacs` | weighted = true | 1406954 | 841.917 |
| `gnm-200-1-weighted.dimacs` | harmonic = true, weighted = true | 1406954 | 765.000 |
| `gnm-1000-1.dimacs` | none | 2772296 | 33,547.417 |
| `gnm-1000-1-weighted.dimacs` | harmonic = true, weighted = true | 50497142 | 270,218.208 |
| `grid-digraph-30x30-1.dimacs` | weighted = true | 4583660600 | 76,435.208 |
