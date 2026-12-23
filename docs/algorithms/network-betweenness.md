# Node and edge betweenness

Maturity: preview. The module is `campion_network::betweenness`, which is its final path,
and its id in run records and `algorithms.toml` is `network.betweenness`. The facade
reaches it as `campion::network::betweenness`, with the `network` feature, which is on by
default. Python reaches it as `campion.network.betweenness`. C++ reaches it through
`campion::network::BetweennessWorkspace`.

## What it does

The betweenness of a node v is the sum, over ordered pairs of other nodes s ≠ t, of
σ(s, t | v) / σ(s, t): the share of the shortest paths from s to t that pass through v. A
pair whose t s does not reach adds nothing. On a `Graph` each unordered pair counts once,
so the sum is halved. The betweenness of an edge is the same sum, over every pair, of the
share of shortest paths that take it. This is NetworkX's `betweenness_centrality` and
`edge_betweenness_centrality`.

`betweenness::solve` takes a `distance::Instance` and `betweenness::Options`, and returns
`Betweenness`, or a `BetweennessError`:

- `as_slice` gives each node's betweenness as an `f64`, indexed by node id, and `of` one
  node's;
- `edges` gives each input edge's betweenness, indexed by edge id, and `of_edge` one
  edge's;
- `maximum` gives the largest node betweenness, or 0 without nodes.

`distance::Instance::check_betweenness` compares a `Betweenness`, solved under given
options, with a slower recomputation, as [the check](#the-check) describes, and
`Betweenness::new` builds a result from elsewhere for it to compare.

`betweenness::BetweennessWorkspace` solves like `solve`, and keeps its buffers between
solves, so a warm workspace repeats a solve on an instance of the same kind, no larger,
under the same counting, without allocating.

Any graph is accepted, connected or not. An empty graph gives empty results.

The tests compare every node and edge value with an exact rational oracle within the
rounding bound below, on small graphs.

## Options and normalisation

`betweenness::Options` has three fields, all off by default:

- `counting`: `Counting::Exact`, the default, counts shortest paths in a checked `u128`,
  and `Counting::Float` in an `f64`;
- `normalized`: divide by the number of pairs, as NetworkX's `normalized=True` does;
- `endpoints`: count each path towards its two ends as well, for the node values, as
  NetworkX's `endpoints=True` does.

Without `normalized` the values are as above. With `endpoints`, a node also gains 1 for
each other node it reaches and each other node that reaches it, halved on a graph. With
`normalized`, the node values of a graph or a digraph are the sums over ordered pairs, not
halved, divided by N(N − 1), where N is n − 1, or n with `endpoints`; the edge values are
the sums over ordered pairs divided by n(n − 1). A graph too small for a pair keeps its
values, which are all 0. On a path 0-1-2 the node values are 0, 1, 0 either way, and with
`endpoints` and `normalized` 2/3, 1, 2/3, as in NetworkX.

## Graph semantics

Shortest paths are those of [the diameter](network-diameter.md#graph-semantics): every
graph is accepted, with self-loops and parallel edges. Without weights a path counts the
edges of the simple graph, so a self-loop is ignored and parallel edges count once. With
weights it is the least sum of weights along a path, so a self-loop never helps and the
lightest of parallel edges serves. The shortest paths, and their counts, are those of the
simple graph that NetworkX's `Graph` or `DiGraph` would hold, with the lightest weight of
each pair. Weights must be strictly positive, finite integers, checked as
[the diameter page](network-diameter.md#weights) describes; a zero, negative or infinite
weight is a `distance::WeightError` when the instance is made.

An edge of a `Graph` runs both ways, and an edge of a `Digraph` from its source to its
target only.

Every input edge gets a value. Parallel edges between the same two nodes, in the same
direction for a digraph, stand for one edge of the simple graph. Each of them as light as
the lightest carries that edge's whole value, so they all show it rather than share it
out; without weights that is all of them. A heavier parallel edge is on no shortest path
and carries 0, and so does a self-loop.

## Exactness and range

Shortest-path counts grow exponentially. On a 35 × 35 grid, corner to corner, σ is
C(68, 34) ≈ 2.8 · 10^19, beyond `u64`. With `Counting::Exact` a count is a checked `u128`,
so that grid solves exactly, and a count beyond `u128::MAX`, such as the 2^130 paths along
a chain of 130 diamonds, is `BetweennessError::CountOverflow`. With `Counting::Float` a
count is an `f64`, which reaches beyond 2^128 but rounds above 2^53; a count or a value
that stops being finite, as along a chain of 1,030 diamonds, is
`BetweennessError::NonFinite`. Finite counts give finite values, since a node's count is at
most that of the node after it on a shortest path.

The values are `f64`, an exception the brief accepts, computed from the counts in a fixed
order: each source's dependencies are summed over the successors in ascending id order, and
the sources run in ascending id order, so a value is a function of the input. Every term
is positive, so relative errors add along a chain of dependencies. Each dependency
δ(v) = Σ σ(v)/σ(w) · (1 + δ(w)) gains at most d + 4 roundings over the largest error of its
successors', for d successors, along at most n − 1 levels. With exact counts every node and
edge value is therefore within a relative (n + 3)² · 2^−53 of the exact rational value,
normalised or not, and a value whose exact value is 0 is exactly 0. Floating counts add the
rounding of the counts themselves once they pass 2^53; the tests allow three times the
bound for them.

The run record's cost is the largest unnormalised node betweenness with three decimal
digits: the adapter's `digits` is 3, so the stored cost is that value times 1000, rounded,
narrowed to `i64` by a checked conversion, and a value that did not fit a finite `i64`
would be an error rather than a wrapped value. An empty graph records 0. The full values
stay in the library result.

## The algorithm

Brandes' algorithm (2001) searches from every source s in ascending id order, breadth
first over the simple graph without weights, or by Dijkstra's algorithm from
`campion-path-search`, `DijkstraWorkspace`, with them, through the same search workspace as
the other distance measures. It orders the reached nodes by distance and then id, counts
σ(s, w) forward along the steps that keep a path shortest, then accumulates each node's
dependency δ(v) backward, adding each step's share to its lightest edges as it goes. It
takes O(nm + n² log n) time and O(n + m) space.

## The check

No small certificate proves a betweenness, since the result does not show the shortest
paths it counts, and keeping every source's shortest-path DAG in the workspace would cost
O(nm) memory. `Instance::check_betweenness` instead recomputes every value. It finds every
distance with the Floyd-Warshall algorithm of `brute_force::DistanceMatrix`, counts the
shortest paths σ(s, t) between every pair from those distances in a checked `u128`, sums
each node's pair dependencies σ(s, v) σ(v, t) / σ(s, t) and each lightest edge's shares
from the counts, and scales them as the options say. It shares nothing with Brandes'
searches.

It requires one value per node and one per edge, and each value within a relative
(n + 3)² · 2^−51 of the recomputed one, which covers the solve's bound and the
recomputation's own rounding; a value whose exact value is 0 must be 0. A count beyond
`u128::MAX` is `BetweennessViolation::CountOverflow`, which means the check cannot
recompute, not that the result is wrong. It counts exactly whatever the options' counting
is, so a result from `Counting::Float` is sure to pass only while its counts stay below
2^53. A pass
means that the two computations agree, not that a certificate holds. It takes
O(n³ + nm) time and O(n²) space, so it suits small and medium graphs and tests.

## The oracle

`campion_network::brute_force::betweenness` enumerates every simple path between every
ordered pair of nodes along the lightest length of each pair, keeps the shortest, and adds
each pair's shares as exact `campion_graph::Ratio` values, or returns `None` when a sum's
denominator does not fit an `i128`. It gives each input edge its pair's value as above.
The number of simple paths grows exponentially, so it serves graphs of a few nodes only.
Its registry entry is `network.brute_force`, experimental.

## Command line

```sh
cargo run --release -p campion-cli -- network betweenness crates/campion-network/tests/fixtures/cycle-with-pendant.txt
```

```text
status: Feasible
summary: 7.000
nodes: 2.5 2 2.5 3.5 7 3.5 0
```

`campion network betweenness` reads its file as `campion network diameter` does: a DIMACS
`p sp` file as a digraph, and a DIMACS `p edge` file, a whitespace edge list, a Matrix
Market coordinate file or a METIS graph as a graph, any of them possibly compressed as
`.gz`, `.xz` or `.zst`.

The `summary` line is the largest node betweenness with three decimal digits, and the `nodes`
line each node's unnormalised betweenness, counted from zero. Here node 4 of a six-cycle
with a pendant node 6 on node 4 lies on every path from node 6 to the five others, and on
its share of the paths around the cycle.

`--edges` adds an `edges` line with each edge's betweenness, in input order. On this
directed four-cycle with a chord, the arcs 2 → 3 and 3 → 0 carry six pairs each:

```sh
cargo run --release -p campion-cli -- network betweenness --edges crates/campion-network/tests/fixtures/chorded-cycle.dimacs
```

```text
status: Feasible
summary: 3.000
nodes: 3 0 3 3
edges: 3 3 6 6 3
```

Without `--weighted` the command counts edges and ignores each edge's weight. With it, it
uses the weights of a `p edge`, `p sp`, METIS or `integer` Matrix Market file, as
`campion network diameter --weighted` does, and refuses an edge list or a PACE file. Here
the heavy parallel edge 1-2 and the self-loop carry nothing:

```sh
cargo run --release -p campion-cli -- network betweenness --weighted --edges crates/campion-network/tests/fixtures/multigraph-path.dimacs
```

```text
status: Feasible
summary: 2.000
nodes: 0 2 2 0
edges: 3 0 4 0 3
```

`--json` prints the run record instead of the summary, with `weighted` and `edges` in the
solver configuration, and the cost as the integer times 1000 with `digits` 3. Its
certificate holds `nodes` and, with `--edges`, `edges`. `--help` lists the exit codes. An
instance that cannot be read, a refused weight, a path count beyond 128 bits and a cost
that does not fit a finite `i64` print an error and exit with code 1. The largest
betweenness is a summary, so the status is always feasible, without a bound, and
`statistics.nodes` is zero, because it does not count search nodes. The
command counts paths exactly and does not normalise; the library offers both options.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`network` feature.

```rust
use campion_graph::{Digraph, EdgeId, Graph, NodeId};
use campion_network::betweenness::{self, BetweennessWorkspace, Counting};
use campion_network::distance::Instance;

// A path 0-1-2 with a parallel edge 1-2 and a self-loop at 2.
let graph = Graph::from_edges(3, &[0, 1, 2, 2], &[1, 2, 1, 2])?;

let found = betweenness::solve(&Instance::undirected(&graph), &betweenness::Options::default())?;
assert_eq!(found.as_slice(), [0.0, 1.0, 0.0]);
assert_eq!(found.edges(), [2.0, 2.0, 2.0, 0.0]);

// With weights only the lighter parallel edge is on a shortest path. A workspace keeps
// its buffers, so a repeated solve allocates nothing.
let weights = [1, 5, 2, 1];
let weighted = Instance::weighted_undirected(&graph, &weights)?;
let mut workspace = BetweennessWorkspace::new();
let found = workspace.solve(&weighted, &betweenness::Options::default())?;
assert_eq!(found.of_edge(EdgeId::new(1)), 0.0);
assert_eq!(found.of_edge(EdgeId::new(2)), 2.0);

// Normalised as NetworkX does, with floating path counts, on a directed path.
let path = Digraph::from_edges(3, &[0, 1], &[1, 2])?;
let options = betweenness::Options { counting: Counting::Float, normalized: true, endpoints: false };
let found = betweenness::solve(&Instance::directed(&path), &options)?;
assert_eq!(found.of(NodeId::new(1)), 0.5);
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Python

`campion.network.betweenness` takes a `campion.graph.Graph` or `Digraph` and optional
`int64` weights, as `campion.network.diameter` does, and the keyword arguments `counting`,
`"exact"` or `"float"`, `normalized` and `endpoints`. It returns `per_node` and `per_edge`
as read-only `float64` arrays, and `maximum`:

```python
from campion import graph, network

# A path 0-1-2 with a second edge 1-2 and a self-loop at 2.
path = graph.Graph(3, [0, 1, 2, 2], [1, 2, 1, 2])

found = network.betweenness(path)
print(found.per_node, found.per_edge, found.maximum)

# A chain of 129 diamonds has 2**129 shortest paths from end to end.
sources = [3 * d + offset for d in range(129) for offset in (0, 0, 1, 2)]
targets = [3 * d + offset for d in range(129) for offset in (1, 2, 3, 3)]
chain = graph.Graph(3 * 129 + 1, sources, targets)
try:
    network.betweenness(chain)
except network.PathCountOverflowError as error:
    print(error)
print(network.betweenness(chain, counting="float").maximum > 0)
```

```text
[0. 1. 0.] [2. 2. 2. 0.] 1.0
a shortest-path count does not fit in 128 bits
True
```

A path count beyond 128 bits under `"exact"`, or one that is not finite under `"float"`,
raises `campion.network.PathCountOverflowError`, a subclass of `OverflowError`, which no
other measure raises. An unknown `counting` raises `ValueError`, and weights raise errors
as for [the diameter](network-diameter.md#python). The solve releases the GIL.

## C++

`campion::network::BetweennessWorkspace` takes what `DiameterWorkspace` takes and
`BetweennessOptions`: `counting`, `Counting::Exact` or `Counting::Float`, `normalized` and
`endpoints`. `BetweennessOptions::defaults()` gives Rust's defaults. Its `solve` returns
`Betweenness`, with `per_node()` and `per_edge()` as `double` spans, and `maximum()`:

```cpp
#include <campion/graph/Graph.hpp>
#include <campion/network/Betweenness.hpp>
#include <campion/network/BetweennessOptions.hpp>
#include <campion/network/BetweennessWorkspace.hpp>
#include <campion/network/Counting.hpp>
#include <campion/network/NetworkError.hpp>

namespace graph = campion::graph;
namespace network = campion::network;

// A path 0-1-2 with a second edge 1-2 and a self-loop at 2.
const std::array<uint32_t, 4> sources{0, 1, 2, 2};
const std::array<uint32_t, 4> targets{1, 2, 1, 2};

auto path = graph::Graph::create(3, sources, targets).ok().value();
auto workspace = network::BetweennessWorkspace::create();
auto options = network::BetweennessOptions::defaults();
auto found = workspace->solve(*path, std::nullopt, options).ok().value();
// found->per_node() is 0, 1, 0, found->per_edge() is 2, 2, 2, 0, and found->maximum() is 1.

// A chain of 129 diamonds has 2^129 shortest paths from end to end.
std::vector<uint32_t> chain_sources;
std::vector<uint32_t> chain_targets;
for (uint32_t left = 0; left < 3 * 129; left += 3) {
    chain_sources.insert(chain_sources.end(), {left, left, left + 1, left + 2});
    chain_targets.insert(chain_targets.end(), {left + 1, left + 2, left + 3, left + 3});
}
auto chain = graph::Graph::create(3 * 129 + 1, chain_sources, chain_targets).ok().value();
auto overflow = workspace->solve(*chain, std::nullopt, options).err();
// overflow is network::NetworkError::PathCountOverflow.
options.counting = network::Counting::Float;
auto rounded = workspace->solve(*chain, std::nullopt, options).ok().value();
// rounded->maximum() is above 0.
```

A path count beyond 128 bits under `Counting::Exact` returns
`NetworkError::PathCountOverflow`, which no other measure returns, and one that is not
finite under `Counting::Float` returns `NotFinite`. Weights give errors as for
[the diameter](network-diameter.md#c).

## Benchmarks

`benchmarks/network-betweenness.toml` selects weighted mode per entry with `weighted = true`
in its options. It holds the closeness manifest's files: the dense random graph of 16 nodes,
with and without weights from 1 to 100; a 4 × 4 strongly connected grid digraph, each arc
weighing from 1 to 1000, and a 30 × 30 one with and without its weights, whose unweighted
path counts exceed 2^53; a directed random graph of 40 nodes and 80 arcs, which is not
strongly connected; a random graph of 200 nodes and 150 edges, with weights from 1 to 20,
which is not connected; and a random graph of 1,000 nodes and 8,000 edges, with and without
weights from 1 to 100. Every known value is a regression value, the solver's own largest
betweenness with three decimal digits. The manifest test checks every cost against its
certificate, and compares the 4 × 4 grid digraph with the library and the oracle. To run
them:

```sh
just bench benchmarks/network-betweenness.toml > target/network-betweenness.jsonl
```

`just crosscheck` compares every node's and edge's betweenness with NetworkX's unnormalised
`betweenness_centrality` and `edge_betweenness_centrality` within a relative 1e-9, and
every cost with NetworkX's largest betweenness times 1000, rounded half up, on the simple
graph of every graph instance and on the digraph of every `p sp` instance, with the
lightest of parallel edges' weights where the entry is weighted.

## Measured results

These figures come from `benchmarks/network-betweenness.toml`, which has a 60-second time
limit. They were measured at commit `2176ef67` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with no contradiction of a known value. The time is that of
the solve alone, from one run of each entry. To reproduce them, run the commands under
[Benchmarks](#benchmarks) from a clean checkout. The output is evidence, so it is not
committed.

| Instance | Options | Largest betweenness × 1000 | Microseconds |
|---|---|---:|---:|
| `gnm-16-1.dimacs` | none | 8961 | 101.666 |
| `gnm-16-1-weighted.dimacs` | weighted = true | 25000 | 85.625 |
| `grid-digraph-4x4-1.dimacs` | weighted = true | 75000 | 62.042 |
| `directed-gnm-40-1.dimacs` | none | 206167 | 116.833 |
| `gnm-200-1-weighted.dimacs` | weighted = true | 2689500 | 2,200.375 |
| `gnm-1000-1.dimacs` | none | 3427568 | 307,078.584 |
| `gnm-1000-1-weighted.dimacs` | weighted = true | 35574667 | 580,385.000 |
| `grid-digraph-30x30-1.dimacs` | none | 37961049 | 90,524.959 |
| `grid-digraph-30x30-1.dimacs` | weighted = true | 135812000 | 182,140.709 |
