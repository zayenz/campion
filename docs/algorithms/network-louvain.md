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
labels: 0 0 0 1 1 1
scale: 196
```

`campion network louvain` reads its file as `campion network diameter` does: a DIMACS
`p edge` file, a whitespace edge list, a Matrix Market coordinate file or a METIS graph,
any of them possibly compressed as `.gz`, `.xz` or `.zst`. It takes the simple graph and
ignores any weights. A DIMACS `p sp` file is a digraph, which it refuses.

The `labels` line is each node's community, counted from zero. The `cost` is the
modularity scaled by q·4m², for resolution p/q and m edges, the exact integer the
library's `Quality` holds as `scaled`, and the `scale` line is q·4m², so the modularity
is exactly cost / scale: here two triangles joined by one edge, with a parallel edge and
a self-loop that the simple graph drops, have m = 7 and Q = 70/196 = 5/14. A graph
without edges has scale 0 and cost 0, and its modularity is taken as 0. The status is
always feasible.

`--resolution` takes an integer, a fraction such as `1/2` or a decimal such as `0.5`,
exactly, and `--seed` the seed of the visiting orders:

```sh
cargo run --release -p campion-cli -- network louvain crates/campion-network/tests/fixtures/two-triangles.txt --resolution 1/2 --seed 3
```

```text
status: Feasible
cost: 238
labels: 0 0 0 1 1 1
scale: 392
```

Here q = 2, so the scale is 2·4·49 = 392. `--json` prints the run record instead of the
summary, with `resolution` in the solver configuration and the seed in its `seed` field.
Its cost is an `i128`, with `costs.type` `"i128"`, so it holds any scaled quality the
library returns, and its certificate holds the `labels` and the `scale`. JSON readers
that parse numbers as `f64` lose precision beyond 2^53, so read the cost and the scale as
integers, as `campion-bench` and `just crosscheck` do. `--help` lists the exit codes. An
instance that cannot be read, a digraph and a negative resolution print an error and exit
with code 1. `statistics.nodes` is zero, because it does not count search nodes.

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
one probability of an edge within a block and a smaller one between blocks. Their mixing
μ, the expected share of a node's edges that leave its block, is between 0.16 and 0.31.
The solver runs with its defaults, resolution 1 and seed 0, and no entry holds a known
value, since Louvain proves no optimum.

`benchmarks/network-louvain-mixed.toml` holds less separated planted partitions, each
with expected degree 20: μ = 0.4, 0.5 and 0.6 on 1,000 nodes in 10 blocks and μ = 0.5 on
5,000 nodes in 20 blocks. All four lie above the detectability threshold of the planted
partition. Each graph runs with seeds 0 to 4, set by `options = { seed = ... }`.

The manifest test recomputes every cost and scale with the evaluator, and on graphs of
at most 32 nodes confirms with `brute_force::improving_move` that no single node can move
to raise the modularity. To run them:

```sh
just bench benchmarks/network-louvain.toml > target/network-louvain.jsonl
just bench benchmarks/network-louvain-mixed.toml > target/network-louvain-mixed.jsonl
```

`just crosscheck` runs each entry with its seed and checks the recorded scale exactly
against 4m² for the simple graph's m edges. It recomputes the modularity of Campion's
communities with NetworkX's `modularity` on the simple graph, which must be the recorded
cost over the scale, taken as an exact fraction. It prints the number of communities that
are not connected, which Louvain allows, and the modularity of NetworkX's
`louvain_communities`, with seed 0, beside them. Only a scale or a recomputation that
disagrees fails the check.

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

On the less separated graphs of `benchmarks/network-louvain-mixed.toml`, Campion ran with
seeds 0 to 4 and NetworkX with seed 0:

| Instance | Campion, seed 0 | Campion, seeds 0–4 | NetworkX `louvain_communities` |
|---|---:|---:|---:|
| `planted-partition-10x100-mu40-11.dimacs` | 0.499878 | 0.499878 | 0.499475 |
| `planted-partition-10x100-mu50-12.dimacs` | 0.400608 | 0.400608–0.400640 | 0.400640 |
| `planted-partition-10x100-mu60-13.dimacs` | 0.284530 | 0.284530–0.297087 | 0.270907 |
| `planted-partition-20x250-mu50-14.dimacs` | 0.440836 | 0.440836–0.451713 | 0.449314 |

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

### Less separated planted partitions

These figures come from `benchmarks/network-louvain-mixed.toml`, which has a 60-second
time limit. They were measured with the change that added this manifest, on top of
commit `261e875e`, built with rustc 1.98.1, on the same Apple M1 Max, in five
interleaved rounds of the public diameter and PageRank manifests and the mixed Louvain
and Leiden manifests. The machine's one-minute load average was between 145 and 156, so
they were measured under load, and absolute times may be high. Every round gave the same
communities for each graph and seed. Q is the modularity of the communities on the
input's simple graph, the recorded cost over the recorded scale, rounded to six
decimals; `just crosscheck` recomputes it with NetworkX. Disconnected counts the
communities whose subgraph is not connected. The time is that of the solve alone, the
median and the range over the five rounds.

| Instance | μ | Seed | Communities | Q | Disconnected | Median µs | Range µs |
|---|---:|---:|---:|---:|---:|---:|---:|
| `planted-partition-10x100-mu40-11.dimacs` | 0.4 | 0 | 10 | 0.499878 | 0 | 2,672.7 | 2,649.3–2,869.7 |
| `planted-partition-10x100-mu40-11.dimacs` | 0.4 | 1 | 10 | 0.499878 | 0 | 2,285.0 | 2,262.0–2,336.6 |
| `planted-partition-10x100-mu40-11.dimacs` | 0.4 | 2 | 10 | 0.499878 | 0 | 2,752.2 | 2,729.5–2,805.9 |
| `planted-partition-10x100-mu40-11.dimacs` | 0.4 | 3 | 10 | 0.499878 | 0 | 2,929.6 | 2,910.9–5,571.2 |
| `planted-partition-10x100-mu40-11.dimacs` | 0.4 | 4 | 10 | 0.499878 | 0 | 3,254.8 | 3,227.5–3,310.5 |
| `planted-partition-10x100-mu50-12.dimacs` | 0.5 | 0 | 10 | 0.400608 | 0 | 3,838.3 | 3,779.1–3,902.4 |
| `planted-partition-10x100-mu50-12.dimacs` | 0.5 | 1 | 10 | 0.400640 | 0 | 3,173.0 | 3,168.1–3,174.1 |
| `planted-partition-10x100-mu50-12.dimacs` | 0.5 | 2 | 10 | 0.400640 | 0 | 3,281.2 | 3,226.4–17,619.0 |
| `planted-partition-10x100-mu50-12.dimacs` | 0.5 | 3 | 10 | 0.400640 | 0 | 4,983.0 | 4,927.6–5,099.0 |
| `planted-partition-10x100-mu50-12.dimacs` | 0.5 | 4 | 10 | 0.400640 | 0 | 3,863.6 | 3,808.5–6,800.0 |
| `planted-partition-10x100-mu60-13.dimacs` | 0.6 | 0 | 8 | 0.284530 | 0 | 6,538.9 | 6,451.4–6,587.8 |
| `planted-partition-10x100-mu60-13.dimacs` | 0.6 | 1 | 8 | 0.285038 | 0 | 6,735.4 | 6,716.4–6,818.7 |
| `planted-partition-10x100-mu60-13.dimacs` | 0.6 | 2 | 8 | 0.291813 | 0 | 6,671.8 | 6,621.9–7,152.8 |
| `planted-partition-10x100-mu60-13.dimacs` | 0.6 | 3 | 10 | 0.297087 | 0 | 5,970.4 | 5,918.2–10,344.8 |
| `planted-partition-10x100-mu60-13.dimacs` | 0.6 | 4 | 9 | 0.293912 | 0 | 6,852.9 | 6,829.1–9,008.5 |
| `planted-partition-20x250-mu50-14.dimacs` | 0.5 | 0 | 16 | 0.440836 | 0 | 15,359.2 | 14,512.1–16,148.2 |
| `planted-partition-20x250-mu50-14.dimacs` | 0.5 | 1 | 17 | 0.444406 | 0 | 21,413.5 | 20,390.2–23,210.3 |
| `planted-partition-20x250-mu50-14.dimacs` | 0.5 | 2 | 20 | 0.451713 | 0 | 20,072.6 | 19,859.0–20,799.6 |
| `planted-partition-20x250-mu50-14.dimacs` | 0.5 | 3 | 16 | 0.440889 | 0 | 16,930.0 | 15,804.8–18,723.7 |
| `planted-partition-20x250-mu50-14.dimacs` | 0.5 | 4 | 17 | 0.442710 | 0 | 18,421.8 | 17,122.8–22,356.8 |

For reference, the planted partition itself, the blocks the generator drew, has this
modularity on each graph:

| Instance | μ | Edges | Planted Q |
|---|---:|---:|---:|
| `planted-partition-10x100-mu40-11.dimacs` | 0.4 | 9,843 | 0.499875 |
| `planted-partition-10x100-mu50-12.dimacs` | 0.5 | 9,874 | 0.399853 |
| `planted-partition-10x100-mu60-13.dimacs` | 0.6 | 9,948 | 0.295452 |
| `planted-partition-20x250-mu50-14.dimacs` | 0.5 | 50,347 | 0.451609 |

Louvain left no community disconnected on these graphs. Up to μ = 0.5 on 1,000 nodes
every seed finds ten communities with modularity at or just above the planted
partition's. At μ = 0.6 the seeds differ: four merge blocks into eight or nine
communities and stay below the planted modularity, and seed 3 finds ten above it. On
5,000 nodes at μ = 0.5 only seed 2 finds twenty communities, above the planted
modularity, and the others merge blocks into 16 or 17 communities, 0.007 to 0.011 below
it.
