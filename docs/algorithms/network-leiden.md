# Connected communities by Leiden

Maturity: preview. The module is `campion_network::leiden`, which is its final path, and
its id in run records and `algorithms.toml` is `network.leiden`. The facade reaches it as
`campion::network::leiden`, with the `network` feature, which is on by default. Python
reaches it as `campion.network.leiden`. C++ reaches it through
`campion::network::LeidenWorkspace`.

## What it does

Leiden partitions a graph's nodes into connected communities of high quality, by
modularity or by the constant Potts model (CPM). With resolution γ, W the total edge
weight, Lc the weight inside community c, dc the sum of its nodes' degrees and nc the
number of its nodes,

- modularity is Q = Σc (Lc/W − γ·dc²/(4W²)), and
- CPM is Σc (Lc − γ·nc(nc − 1)/2),

as `campion_network::modularity` defines them. Finding the best partition under either is
NP-hard, and Leiden is a heuristic: it finds a good partition, not a proven best one.
Unlike Louvain, it never returns a community that falls apart into pieces with no edge
between them.

`leiden::solve` takes a `modularity::Instance` and `leiden::Options`, and returns
`Communities`, or a `LeidenError`:

- `labels` gives each node's community, numbered from zero in order of each community's
  lowest node. Every community is connected.
- `quality` gives the partition's quality as an exact `Quality`: for modularity the
  integer q·4W²·Q with its scale q·4W², and for CPM the integer q·CPM with its scale q,
  for resolution p/q. These are the values that `Instance::modularity` and
  `Instance::cpm` give for those labels.

`Options` has an `objective`, `modularity::Objective::Modularity` by default or
`Objective::Cpm`, a `resolution`, a `campion_graph::Ratio` that is 1 by default and must
not be negative, and a `seed`, 0 by default. `leiden::LeidenWorkspace` solves like `solve`
and keeps its buffers between solves, so a warm workspace repeats a solve on an instance
with no more nodes and no more edges without allocating.

A negative resolution is `LeidenError::NegativeResolution`: a node could then gain by
joining a community it has no edge to, which local moving never considers. A graph whose
scaled gains could overflow `i128` is `LeidenError::Overflow`, refused before any move:
for modularity when q·4W² or 8p·W² overflows, and for CPM when q·W or p·n² does. A graph
without edges, the empty graph included, keeps every node in a community of its own.

CPM at resolution 1 keeps every node of an unweighted graph apart, since joining two
nodes gains at most their one edge and costs one pair, and a move must gain strictly. A
resolution below the graph's density inside communities, such as 1/2 or 1/10, is the
usual choice.

## Graph semantics

The instance decides how the graph counts, as the evaluator does. `Instance::unweighted`
takes the simple graph underneath, so self-loops are ignored and parallel edges count
once, as in NetworkX's `Graph`. `Instance::weighted` takes non-negative integer weights,
counting every parallel edge and a self-loop of weight w as w inside its node's
community and 2w in its degree, as NetworkX's `modularity` does on a weighted
`MultiGraph`. Leiden merges parallel edges into one of their summed weight, and an edge
of weight zero counts for nothing, so it connects no community. A digraph is refused
when the instance is made.

## The algorithm

Leiden (Traag, Waltman and van Eck, 2019) starts with every node in a community of its
own and repeats three phases:

- **Local moving.** Move single nodes between communities as
  [Louvain](network-louvain.md) does: visit the nodes in an order drawn from the seed and
  move each to the neighbouring community, or a community of its own, that gains the
  most, until a pass over every node moves none. Campion uses Louvain's passes rather
  than the paper's queue of nodes to revisit.
- **Refinement.** Split each community into subcommunities. Every node starts alone;
  the nodes are visited in an order drawn from the seed, and each node that is still
  alone and well connected to the rest of its community may join a subcommunity of the
  same community that it has an edge to and that is itself well connected to the rest
  of the community. A node or subcommunity is well connected when joining it to the rest
  of its community would not lower the quality, the paper's condition
  E(v, C − v) ≥ γ‖v‖(‖C‖ − ‖v‖) in scaled form. Among the merges that do not lower the
  quality, staying alone included, the node draws one with probability proportional to
  exp(ΔH/θ). Each subcommunity is connected.
- **Aggregation.** Merge each subcommunity into one node, with a self-loop for the
  weight inside it and an edge to each other subcommunity for the weight between them,
  and start local moving on these nodes from the communities found, so that a community
  can still split along its subcommunities.

A round of these phases ends when every community is a single aggregate node, which is
connected. The paper's loop would repeat forever where refinement merges nothing while a
community still has more than one node, for instance a community that is not
connected, so there Campion splits each community into its connected parts and ends the
round. Rounds repeat, each from the original nodes in the communities found, until one
neither moves a node nor splits a community. Every community of the result is
connected, and no single-node move raises the quality, since the last round's first pass
moved no original node. Each move raises the quality and a split never lowers it, so
the run ends.

A node's weight in the penalty is its degree for modularity and its number of original
nodes for CPM. Moving a node of weight x, whose edges weigh w into community C of weight
X without it, from a community of its own into C, gains q·4W·w − 2p·x·X for modularity,
scaled by q·4W², and q·w − p·x·X for CPM, scaled by q. Local moving compares these exact
integers, never floats, and so does refinement when it decides which nodes and
subcommunities are well connected and which merges do not lower the quality. A node
stays in its community unless another gains strictly more, and of two other communities
that gain the same it takes the lower numbered one.

Refinement's draw is the one step in floating point. ΔH is the gain divided by the
scale, the change in Q or in CPM, and θ is fixed at 0.01, the paper's default and
NetworkX's. NetworkX applies θ to m·ΔQ for modularity, so its draw favours the best merge
more strongly. The draw takes a uniform number from the top 53 bits of `campion-random`'s
SplitMix64 stream, the same stream that draws the visiting orders by Fisher-Yates
shuffles. The visiting orders and every eligibility test are the same on every
platform, but `f64` `exp` may round differently from one platform to another, so the
same instance and seed always give the same partition on one platform and may give
another elsewhere. Each pass takes O(n + m) time, and the whole run O(n + m) space.

## Checks

There is no checker, since no certificate proves a heuristic's quality. The tests check
the post-conditions on small generated multigraphs, with and without weights, self-loops
and parallel edges, for both objectives at several resolutions and seeds: the evaluator
and the exact-rational oracles `brute_force::modularity` and `brute_force::cpm`
recompute the reported quality; `brute_force::disconnected_block` finds no community
that is not connected; `brute_force::improving_move`, which scores every single-node
move with the oracle, finds none that raises the quality; the labels are numbered in
order of each community's lowest node; and the same seed repeats the partition.

The paper's Fig. 2 shows how Louvain can leave a community disconnected: a node that
bridges two parts of its community moves to another community, and neither part can
leave on its own. The tests build that graph, with weights: node 0 bridges the triangles
1-2-3 and 4-5-6 by edges of weight 4 to nodes 1 and 4, and is tied by edges of weight 4
to every node of a 5-clique of weight 2. With seed 0, Louvain returns the triangles as
one community without node 0, and Leiden returns each triangle as a community of its
own, of higher modularity.

## Command line

```sh
cargo run --release -p campion-cli -- network leiden crates/campion-network/tests/fixtures/two-triangles.txt
```

```text
status: Feasible
cost: 70
labels: 0 0 0 1 1 1
scale: 196
```

`campion network leiden` reads its file as `campion network diameter` does: a DIMACS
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

`--cpm` maximises CPM instead, and the cost is then the CPM quality scaled by q, with
scale q.
`--resolution` takes an integer, a fraction such as `1/2` or a decimal such as `0.5`,
exactly, and `--seed` the seed of the visiting orders and of refinement's draws:

```sh
cargo run --release -p campion-cli -- network leiden crates/campion-network/tests/fixtures/two-triangles.txt --cpm --resolution 1/2 --seed 3
```

```text
status: Feasible
cost: 6
labels: 0 0 0 1 1 1
scale: 2
```

Here q = 2, and each triangle holds 3 edges and 3 pairs of nodes, so the cost is 2·6 −
1·6 and the CPM quality is 6/2 = 3. `--json` prints the run record instead of the
summary, with `quality`, `modularity` or `cpm`, and `resolution` in the solver
configuration and the seed in its `seed` field. Its cost is an `i128`, with `costs.type`
`"i128"`, so it holds any scaled quality the library returns, and its certificate holds
the `labels` and the `scale`. JSON readers that parse numbers as `f64` lose precision
beyond 2^53, so read the cost and the scale as integers, as `campion-bench` and `just
crosscheck` do. `--help` lists the exit codes. An instance that cannot be read, a digraph
and a negative resolution print an error and exit with code 1. `statistics.nodes` is
zero, because it does not count search nodes.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`network` feature.

```rust
use campion_graph::{Graph, Ratio};
use campion_network::leiden::{self, LeidenWorkspace, Options};
use campion_network::modularity::{Instance, Objective};

// Two triangles joined by the edge 2-3.
let graph = Graph::from_edges(6, &[0, 1, 2, 3, 4, 5, 2], &[1, 2, 0, 4, 5, 3, 3])?;
let instance = Instance::unweighted((&graph).into())?;

let found = leiden::solve(&instance, &Options::default())?;
assert_eq!(found.labels, [0, 0, 0, 1, 1, 1]);
assert_eq!(found.quality, instance.modularity(&found.labels, Ratio::from_integer(1))?);

// CPM at resolution 1/2 keeps the triangles. A workspace keeps its buffers, so a
// repeated solve allocates nothing.
let mut workspace = LeidenWorkspace::new();
let options = Options { objective: Objective::Cpm, resolution: Ratio::new(1, 2).unwrap(), seed: 7 };
let found = workspace.solve(&instance, &options)?;
assert_eq!(found.labels, [0, 0, 0, 1, 1, 1]);
assert_eq!(found.quality, instance.cpm(&found.labels, options.resolution)?);
assert_eq!(found.quality.to_f64(), 3.0);
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Python

`campion.network.leiden` takes what `campion.network.louvain` takes and the keyword
argument `objective`, `"modularity"` or `"cpm"`, and returns the same `Communities`, whose
`scale` is q for CPM:

```python
from fractions import Fraction

from campion import graph, network

# Two triangles joined by the edge 2-3.
triangles = graph.Graph(6, [0, 1, 2, 3, 4, 5, 2], [1, 2, 0, 4, 5, 3, 3])

found = network.leiden(triangles)
print(found.labels, found.quality)
cpm = network.leiden(triangles, objective="cpm", resolution=Fraction(1, 2))
print(cpm.labels, cpm.quality, cpm.scaled, cpm.scale)
```

```text
[0 0 0 1 1 1] 5/14
[0 0 0 1 1 1] 3 6 2
```

Errors are those of [Louvain](network-louvain.md#python), and an unknown objective raises
`ValueError`. The solve releases the GIL.

## C++

`campion::network::LeidenWorkspace` takes what `LouvainWorkspace` takes, with
`LeidenOptions`, which add the `objective`, `Objective::Modularity` or `Objective::Cpm`,
and returns the same `Communities`:

```cpp
#include <campion/graph/Graph.hpp>
#include <campion/network/Communities.hpp>
#include <campion/network/LeidenOptions.hpp>
#include <campion/network/LeidenWorkspace.hpp>
#include <campion/network/Objective.hpp>

namespace graph = campion::graph;
namespace network = campion::network;

// Two triangles joined by the edge 2-3.
const std::array<uint32_t, 7> sources{0, 1, 2, 3, 4, 5, 2};
const std::array<uint32_t, 7> targets{1, 2, 0, 4, 5, 3, 3};

auto triangles = graph::Graph::create(6, sources, targets).ok().value();
auto workspace = network::LeidenWorkspace::create();
auto options = network::LeidenOptions::defaults();
auto found = workspace->solve(*triangles, std::nullopt, options).ok().value();
// found->labels() is 0, 0, 0, 1, 1, 1, and found->quality() is 5/14.
options.objective = network::Objective::Cpm;
options.resolution = {.numerator = 1, .denominator = 2};
auto cpm = workspace->solve(*triangles, std::nullopt, options).ok().value();
// cpm->labels() is the same, and cpm->quality() is 3/1.
```

Errors are those of [Louvain](network-louvain.md#c).

## Benchmarks

`benchmarks/network-leiden.toml` holds the three planted-partition graphs of
`benchmarks/network-louvain.toml`, from the `planted_partition` source: 32 nodes in 4
blocks, 500 in 10 and 5,000 in 20, each with one probability of an edge within a block
and a smaller one between blocks. The solver runs with its defaults, modularity at
resolution 1 and seed 0, and no entry holds a known value, since Leiden proves no
optimum.

`benchmarks/network-leiden-mixed.toml` runs the less separated planted partitions of
`benchmarks/network-louvain-mixed.toml`, with mixing μ = 0.4, 0.5 and 0.6 on 1,000 nodes
in 10 blocks and μ = 0.5 on 5,000 nodes in 20 blocks, each with seeds 0 to 4, set by
`options = { seed = ... }`. [Louvain](network-louvain.md#benchmarks) describes the graphs.

The manifest test recomputes every cost and scale with the evaluator, confirms with
`brute_force::disconnected_block` that every community is connected, and on graphs of at
most 32 nodes confirms with `brute_force::improving_move` that no single node can move to
raise the modularity. To run them:

```sh
just bench benchmarks/network-leiden.toml > target/network-leiden.jsonl
just bench benchmarks/network-leiden-mixed.toml > target/network-leiden-mixed.jsonl
```

`just crosscheck` runs each entry with its seed and checks the recorded scale exactly
against 4m² for the simple graph's m edges. It recomputes the modularity of Campion's
communities with NetworkX's `modularity` on the simple graph, which must be the recorded
cost over the scale, taken as an exact fraction, and checks with NetworkX's
`is_connected` that each community is connected. It prints the
modularity of NetworkX's `leiden_communities`, with `metric="modularity"` and seed 0,
beside it. NetworkX's default metric is CPM, hence the explicit metric. A NetworkX whose
`leiden_communities` needs a backend raises `NotImplementedError`, and its
`louvain_communities` gives the reference instead. Only a scale or a recomputation that
disagrees or a community that is not connected fails the check.

## Comparison with NetworkX

NetworkX's Leiden revisits nodes from a queue, applies θ to another scale and breaks ties
differently, so the two find different partitions in general, and quality, not the
partition, is compared. On the manifest's graphs, at resolution 1 and seed 0 for both,
the modularity of the two partitions, as NetworkX's `modularity` computes it, with
NetworkX 3.7, was:

| Instance | Campion | NetworkX `leiden_communities` |
|---|---:|---:|
| `planted-partition-4x8-1.dimacs` | 0.479070 | 0.463252 |
| `planted-partition-10x50-2.dimacs` | 0.586382 | 0.586382 |
| `planted-partition-20x250-3.dimacs` | 0.791219 | 0.791219 |

On the less separated graphs of `benchmarks/network-leiden-mixed.toml`, Campion ran with
seeds 0 to 4 and NetworkX with seed 0:

| Instance | Campion, seed 0 | Campion, seeds 0–4 | NetworkX `leiden_communities` |
|---|---:|---:|---:|
| `planted-partition-10x100-mu40-11.dimacs` | 0.499878 | 0.499878 | 0.499764 |
| `planted-partition-10x100-mu50-12.dimacs` | 0.400608 | 0.400608–0.400640 | 0.400640 |
| `planted-partition-10x100-mu60-13.dimacs` | 0.284459 | 0.284459–0.300242 | 0.267332 |
| `planted-partition-20x250-mu50-14.dimacs` | 0.440836 | 0.440836–0.451713 | 0.449525 |

Every community of Campion's partitions was connected. These are a comparison, not a
requirement: on other graphs or seeds either may find the higher modularity.

## Measured results

These figures come from `benchmarks/network-leiden.toml`, which has a 60-second time limit.
They were measured at commit `0f7c0bb6` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with no contradiction. The cost is the modularity scaled
by 4m², and the time is that of the solve alone, from one run of each entry. To reproduce
them, run the commands under [Benchmarks](#benchmarks) from a clean checkout. The output
is evidence, so it is not committed.

| Instance | Communities | Cost | Microseconds |
|---|---:|---:|---:|
| `planted-partition-4x8-1.dimacs` | 4 | 9934 | 104.417 |
| `planted-partition-10x50-2.dimacs` | 10 | 29227380 | 1,622.125 |
| `planted-partition-20x250-3.dimacs` | 20 | 4386515150 | 21,253.333 |

### Less separated planted partitions

These figures come from `benchmarks/network-leiden-mixed.toml`, which has a 60-second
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
| `planted-partition-10x100-mu40-11.dimacs` | 0.4 | 0 | 10 | 0.499878 | 0 | 6,085.9 | 5,960.4–12,414.5 |
| `planted-partition-10x100-mu40-11.dimacs` | 0.4 | 1 | 10 | 0.499878 | 0 | 4,613.5 | 4,492.8–8,117.9 |
| `planted-partition-10x100-mu40-11.dimacs` | 0.4 | 2 | 10 | 0.499878 | 0 | 6,724.2 | 6,682.1–16,807.7 |
| `planted-partition-10x100-mu40-11.dimacs` | 0.4 | 3 | 10 | 0.499878 | 0 | 6,873.6 | 6,397.2–12,727.0 |
| `planted-partition-10x100-mu40-11.dimacs` | 0.4 | 4 | 10 | 0.499878 | 0 | 6,874.0 | 6,782.6–7,789.0 |
| `planted-partition-10x100-mu50-12.dimacs` | 0.5 | 0 | 10 | 0.400608 | 0 | 7,474.4 | 7,456.7–13,352.7 |
| `planted-partition-10x100-mu50-12.dimacs` | 0.5 | 1 | 10 | 0.400640 | 0 | 5,504.1 | 5,488.5–5,536.8 |
| `planted-partition-10x100-mu50-12.dimacs` | 0.5 | 2 | 10 | 0.400640 | 0 | 6,861.1 | 6,803.5–6,884.1 |
| `planted-partition-10x100-mu50-12.dimacs` | 0.5 | 3 | 10 | 0.400640 | 0 | 8,207.2 | 8,127.8–12,136.9 |
| `planted-partition-10x100-mu50-12.dimacs` | 0.5 | 4 | 10 | 0.400640 | 0 | 7,423.8 | 7,259.7–12,588.2 |
| `planted-partition-10x100-mu60-13.dimacs` | 0.6 | 0 | 8 | 0.284459 | 0 | 9,418.8 | 9,327.0–9,542.1 |
| `planted-partition-10x100-mu60-13.dimacs` | 0.6 | 1 | 8 | 0.285458 | 0 | 11,394.4 | 11,347.2–11,504.2 |
| `planted-partition-10x100-mu60-13.dimacs` | 0.6 | 2 | 8 | 0.289803 | 0 | 9,860.1 | 9,827.5–9,974.9 |
| `planted-partition-10x100-mu60-13.dimacs` | 0.6 | 3 | 10 | 0.300242 | 0 | 13,408.0 | 13,375.3–28,603.2 |
| `planted-partition-10x100-mu60-13.dimacs` | 0.6 | 4 | 9 | 0.295745 | 0 | 18,702.0 | 18,383.2–18,789.4 |
| `planted-partition-20x250-mu50-14.dimacs` | 0.5 | 0 | 16 | 0.440836 | 0 | 29,459.8 | 29,298.0–32,972.1 |
| `planted-partition-20x250-mu50-14.dimacs` | 0.5 | 1 | 17 | 0.444406 | 0 | 40,968.5 | 39,743.3–47,686.4 |
| `planted-partition-20x250-mu50-14.dimacs` | 0.5 | 2 | 20 | 0.451713 | 0 | 41,635.1 | 41,332.1–48,214.1 |
| `planted-partition-20x250-mu50-14.dimacs` | 0.5 | 3 | 16 | 0.440889 | 0 | 30,059.5 | 28,926.7–51,615.2 |
| `planted-partition-20x250-mu50-14.dimacs` | 0.5 | 4 | 17 | 0.442710 | 0 | 34,572.0 | 30,380.2–38,007.5 |

For reference, the planted partition itself, the blocks the generator drew, has this
modularity on each graph:

| Instance | μ | Edges | Planted Q |
|---|---:|---:|---:|
| `planted-partition-10x100-mu40-11.dimacs` | 0.4 | 9,843 | 0.499875 |
| `planted-partition-10x100-mu50-12.dimacs` | 0.5 | 9,874 | 0.399853 |
| `planted-partition-10x100-mu60-13.dimacs` | 0.6 | 9,948 | 0.295452 |
| `planted-partition-20x250-mu50-14.dimacs` | 0.5 | 50,347 | 0.451609 |

Every community was connected, as Leiden guarantees. On these graphs Leiden's exact
modularity equals Louvain's on 14 of the 20 runs, is above it on four and below it on
two, always within 0.004, and Leiden takes about twice the time. At μ = 0.6 seeds 3 and
4 end above the planted modularity, and the other three merge blocks into eight
communities below it. Leiden's refinement draws with `f64` `exp`, so a seed gives these
communities on this platform and may give others elsewhere.
