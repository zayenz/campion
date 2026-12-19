# Communities by Louvain

Maturity: preview. The module is `campion_network::louvain`, which is its final path, and
its id in run records and `algorithms.toml` is `network.louvain`. The facade reaches it as
`campion::network::louvain`, with the `network` feature, which is on by default. Python
reaches it as `campion.network.louvain`. C++ reaches it through
`campion::network::LouvainWorkspace`.

## What it does

Louvain partitions a graph's nodes into communities of high modularity. With resolution
γ, modularity is Q = Σc (Lc/W − γ·dc²/(4W²)), where W is the total edge weight, Lc the
weight inside community c and dc the sum of its nodes' degrees, as
`campion_network::modularity` defines it.
Finding the partition of greatest modularity is NP-hard, and Louvain is a heuristic: it
finds a good partition, not a proven best one.

`louvain::solve` takes a `modularity::Instance` and `louvain::Options`, and returns
`Communities`, or a `LouvainError`:

- `labels` gives each node's community, numbered from zero in order of each community's
  lowest node;
- `modularity` gives the partition's modularity as an exact `Quality`, the integer
  q·4W²·Q with its scale q·4W², for resolution p/q, the value that
  `Instance::modularity` gives for those labels.

`Options` has a `resolution`, a `campion_graph::Ratio` that is 1 by default and must not
be negative, and a `seed`, 0 by default. `louvain::LouvainWorkspace` solves like `solve`
and keeps its buffers between solves, so a warm workspace repeats a solve on an instance
with no more nodes and no more edges without allocating.

A negative resolution is `LouvainError::NegativeResolution`: a node could then gain by
joining a community it has no edge to, which local moving never considers. A graph whose
q·4W² or 8p·W² overflows `i128` is `LouvainError::Overflow`, refused before any move. A
graph without edges, the empty graph included, keeps every node in a community of its
own, with modularity 0.

## Graph semantics

The instance decides how the graph counts, as the evaluator does. `Instance::unweighted`
takes the simple graph underneath, so self-loops are ignored and parallel edges count
once, as in NetworkX's `Graph`. `Instance::weighted` takes non-negative integer weights,
counting every parallel edge and a self-loop of weight w as w inside its node's
community and 2w in its degree, as NetworkX's `modularity` does on a weighted
`MultiGraph`. Louvain merges parallel edges into one of their summed weight, and an edge
of weight zero counts for nothing. A digraph is refused when the instance is made.

## The algorithm

Louvain (Blondel, Guillaume, Lambiotte and Lefebvre, 2008) starts with every node in a
community of its own and repeats two phases:

- **Local moving.** Visit the nodes in an order drawn from the seed and move each to the
  neighbouring community, or a community of its own, that gains the most modularity,
  until a pass over every node moves none.
- **Aggregation.** Merge each community into one node, with a self-loop for the weight
  inside it and an edge to each other community for the weight between them, and move
  those nodes in turn.

It stops when local moving on an aggregate moves nothing. Moving a whole aggregate can
leave a single node better placed elsewhere, so Campion then moves the original nodes
again, from the communities found, and aggregates again whenever they move. It ends when
a pass over the original nodes moves none, so no single-node move raises the modularity
of the result. Each move raises the modularity, which takes finitely many values, so the
run ends.

Moving node i, of degree kᵢ, out of every community and into community C, whose other
nodes' degrees sum to d_C and to which i's edges weigh k_{i,C}, gains q·4W·k_{i,C} −
2p·kᵢ·d_C, scaled by q·4W², over leaving it alone. Gains are compared as these exact
integers, never as floats. A node stays in its community unless another gains strictly
more, and of two other communities that gain the same it takes the lower numbered one.

The seed draws one visiting order for each round of local moving, by a Fisher-Yates
shuffle from `campion-random`'s SplitMix64 stream, the same on every platform, so the
same instance and seed always give the same partition. Each pass takes O(n + m) time,
and the whole run O(n + m) space.

## Checks

There is no checker, since no certificate proves a heuristic's quality. The tests check
the post-conditions on small generated multigraphs, with and without weights, self-loops
and parallel edges, at several resolutions and seeds: the evaluator and the exact-rational
oracle `brute_force::modularity` recompute the reported modularity;
`brute_force::improving_move`, which scores every single-node move with that oracle,
finds none that raises it; the labels are numbered in order of each community's lowest
node; and the same seed repeats the partition.

## Command line

```sh
cargo run --release -p campion-cli -- network louvain crates/campion-network/tests/fixtures/two-triangles.txt
```

```text
status: Feasible
cost: 70
assignment: 0 0 0 1 1 1
```

`campion network louvain` reads its file as `campion network diameter` does: a DIMACS
`p edge` file, a whitespace edge list, a Matrix Market coordinate file or a METIS graph,
any of them possibly compressed as `.gz`, `.xz` or `.zst`. It takes the simple graph and
ignores any weights. A DIMACS `p sp` file is a digraph, which it refuses.

The `assignment` line is each node's community, counted from zero. The `cost` is the
modularity scaled by q·4m², for resolution p/q and m edges, narrowed to `i64` by a
checked conversion: here two triangles joined by one edge, with a parallel edge and a
self-loop that the simple graph drops, have m = 7 and Q = 70/196 = 5/14. The full
`Quality` stays in the library result. The status is always feasible.

`--resolution` takes an integer, a fraction such as `1/2` or a decimal such as `0.5`,
exactly, and `--seed` the seed of the visiting orders:

```sh
cargo run --release -p campion-cli -- network louvain crates/campion-network/tests/fixtures/two-triangles.txt --resolution 1/2 --seed 3
```

```text
status: Feasible
cost: 238
assignment: 0 0 0 1 1 1
```

Here q = 2, so the cost is scaled by 2·4·49. `--json` prints the run record instead of the
summary, with `resolution` in the solver configuration and the seed in its `seed` field.
`--help` lists the exit codes. An instance that cannot be read, a digraph, a negative
resolution and a cost that does not fit a finite `i64` print an error and exit with
code 1. `statistics.nodes` is zero, because it does not count search nodes.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`network` feature.

```rust
use campion_graph::{Graph, Ratio};
use campion_network::louvain::{self, LouvainWorkspace, Options};
use campion_network::modularity::Instance;

// Two triangles joined by the edge 2-3.
let graph = Graph::from_edges(6, &[0, 1, 2, 3, 4, 5, 2], &[1, 2, 0, 4, 5, 3, 3])?;
let instance = Instance::unweighted((&graph).into())?;

let found = louvain::solve(&instance, &Options::default())?;
assert_eq!(found.labels, [0, 0, 0, 1, 1, 1]);
assert_eq!(found.modularity, instance.modularity(&found.labels, Ratio::from_integer(1))?);

// With a heavy bridge and resolution 1/2, one community holds every node, of modularity
// 1 − 1/2. A workspace keeps its buffers, so a repeated solve allocates nothing.
let weights = [1, 1, 1, 1, 1, 1, 9];
let weighted = Instance::weighted((&graph).into(), &weights)?;
let mut workspace = LouvainWorkspace::new();
let options = Options { resolution: Ratio::new(1, 2).unwrap(), seed: 7 };
let found = workspace.solve(&weighted, &options)?;
assert_eq!(found.labels, [0; 6]);
assert_eq!(found.modularity.to_f64(), 0.5);
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Python

`campion.network.louvain` takes a `campion.graph.Graph`, optional non-negative `int64`
weights, one per edge, and the keyword arguments `resolution`, a `Fraction` or an `int`,
and `seed`. It returns `labels` as a read-only `int64` array, and the modularity as an
exact `Fraction`, `quality`, and as Rust's scaled integer, `scaled` over `scale`:

```python
from fractions import Fraction

from campion import graph, network

# Two triangles joined by the edge 2-3.
triangles = graph.Graph(6, [0, 1, 2, 3, 4, 5, 2], [1, 2, 0, 4, 5, 3, 3])

found = network.louvain(triangles)
print(found.labels, found.quality, found.scaled, found.scale)
print(network.louvain(triangles, resolution=Fraction(1, 2), seed=3).quality)
```

```text
[0 0 0 1 1 1] 5/14 70 196
17/28
```

Without weights the graph is its simple graph, and with them every edge adds its weight, as
[the multigraph example](network-diameter.md#parallel-edges-and-self-loops-in-python)
shows. A negative resolution and refused weights raise `ValueError`, and a `Digraph`
raises `TypeError`. The solve releases the GIL.

## C++

`campion::network::LouvainWorkspace` takes a `campion::graph::Graph`, optional
non-negative `int64_t` weights, one per edge, and `LouvainOptions`: the `resolution`, a
`campion::graph::Ratio`, and the `seed`, whose `defaults()` are Rust's. Its `solve`
returns `Communities`, with `labels()` as a `size_t` span and the modularity as an exact
`Ratio` in lowest terms, `quality()`:

```cpp
#include <campion/graph/Graph.hpp>
#include <campion/network/Communities.hpp>
#include <campion/network/LouvainOptions.hpp>
#include <campion/network/LouvainWorkspace.hpp>

namespace graph = campion::graph;
namespace network = campion::network;

// Two triangles joined by the edge 2-3.
const std::array<uint32_t, 7> sources{0, 1, 2, 3, 4, 5, 2};
const std::array<uint32_t, 7> targets{1, 2, 0, 4, 5, 3, 3};

auto triangles = graph::Graph::create(6, sources, targets).ok().value();
auto workspace = network::LouvainWorkspace::create();
auto found = workspace->solve(*triangles, std::nullopt, network::LouvainOptions::defaults()).ok().value();
// found->labels() is 0, 0, 0, 1, 1, 1, and found->quality() is 5/14.
const network::LouvainOptions half{.resolution = {.numerator = 1, .denominator = 2}, .seed = 3};
auto halved = workspace->solve(*triangles, std::nullopt, half).ok().value();
// halved->quality() is 17/28.
```

Rust's scaled quality, here 70 over 196, crosses in lowest terms, and a part that does not
fit an `int64_t` returns `NetworkError::OutOfRange`. Without weights the graph is its
simple graph, and with them every edge adds its weight, as
[the multigraph example](network-diameter.md#parallel-edges-and-self-loops-in-c) shows. A
negative resolution or one with denominator 0 returns `InvalidOption`, a weight span
without one weight per edge `WeightCount`, a negative weight `InvalidWeight`, and weights
so large that a scaled gain could overflow `Overflow`. Only a `Graph` is accepted.

## Benchmarks

`benchmarks/network-louvain.toml` holds three planted-partition graphs, from the
`planted_partition` source: 32 nodes in 4 blocks, 500 in 10 and 5,000 in 20, each with
one probability of an edge within a block and a smaller one between blocks. The solver
runs with its defaults, resolution 1 and seed 0, and no entry holds a known value, since
Louvain proves no optimum. The manifest test recomputes every cost with the evaluator,
and on the 32-node graph confirms with `brute_force::improving_move` that no single node
can move to raise it. To run them:

```sh
just bench benchmarks/network-louvain.toml > target/network-louvain.jsonl
```

`just crosscheck` recomputes the modularity of Campion's communities with NetworkX's
`modularity` on the simple graph, which must be the recorded cost over 4m², and prints
the modularity of NetworkX's `louvain_communities`, with seed 0, beside it. Only a
recomputation that disagrees fails the check.

## Comparison with NetworkX

NetworkX's Louvain visits nodes in another order and breaks ties differently, so the two
find different partitions in general, and quality, not the partition, is compared. On the
manifest's graphs, at resolution 1 and seed 0 for both, the modularity of the two
partitions, as NetworkX's `modularity` computes it, was:

| Instance | Campion | NetworkX `louvain_communities` |
|---|---:|---:|
| `planted-partition-4x8-1.dimacs` | 0.479070 | 0.479070 |
| `planted-partition-10x50-2.dimacs` | 0.586382 | 0.586382 |
| `planted-partition-20x250-3.dimacs` | 0.791219 | 0.791219 |

These are a comparison, not a requirement: on other graphs or seeds either may find the
higher modularity.

## Measured results

These figures come from `benchmarks/network-louvain.toml`, which has a 60-second time limit.
They were measured at commit `0f7c0bb6` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with no contradiction. The cost is the modularity scaled
by 4m², and the time is that of the solve alone, from one run of each entry. To reproduce
them, run the commands under [Benchmarks](#benchmarks) from a clean checkout. The output
is evidence, so it is not committed.

| Instance | Communities | Cost | Microseconds |
|---|---:|---:|---:|
| `planted-partition-4x8-1.dimacs` | 4 | 9934 | 99.583 |
| `planted-partition-10x50-2.dimacs` | 10 | 29227380 | 736.334 |
| `planted-partition-20x250-3.dimacs` | 20 | 4386515150 | 9,248.792 |
