# PageRank

Maturity: preview. The module is `campion_network::pagerank`, which is its final path, and
its id in run records and `algorithms.toml` is `network.pagerank`. The facade reaches it
as `campion::network::pagerank`, with the `network` feature, which is on by default.
Python reaches it as `campion.network.pagerank`. C++ reaches it through
`campion::network::PageRankWorkspace`.

## What it does

PageRank scores the nodes of a graph by a random surfer, who follows a link out of its
node with probability α and otherwise jumps to a node drawn from the personalisation
vector v. The scores are the stationary distribution x* = αPᵀx* + (1−α)v, where P is the
row-stochastic transition matrix. Plain PageRank has the uniform v, and personalised
PageRank any other.

- `pagerank::solve` takes the `Links` of a `Graph` or `Digraph` and `pagerank::Options`,
  and returns a `PageRank`: `scores`, one per node, `iterations`, `residual`,
  `error_bound` and `converged`.
- `pagerank::PageRankWorkspace` solves like `solve`, and keeps its buffers between solves,
  so a warm workspace repeats a solve on a graph with no more nodes and arcs without
  allocating.
- `Links::check_pagerank` recomputes the residual from the input and the scores alone.

`pagerank::Options` holds:

- `alpha`, strictly between 0 and 1, by default 0.85;
- `personalisation`, one non-negative weight per node, or `None` for the uniform
  vector, the default. The weights must sum to one within 1e-9. The solver,
  checker and oracle divide each weight by the actual sum before using it.
- `dangling`, where a node without out-links sends its score: `Dangling::Personalisation`
  along v, the default and what NetworkX does, or `Dangling::Uniform` to every node
  equally. Gleich calls these strongly and weakly preferential;
- `tolerance`, by default 1e-12: the solve stops once the residual is at most n times it,
  as NetworkX scales its tolerance;
- `max_iterations`, by default 1000.

An α outside (0, 1), a negative tolerance, and a personalisation vector of the wrong
length, with a negative or non-finite weight, or whose weights do not sum to one, are
errors, each a named `PageRankError`. An empty graph gives an empty vector after zero
iterations. Reaching the iteration limit is not an error: the result holds the scores
with their residual and error bound, and `converged` is false.

## Graph semantics

A `Digraph` counts each edge as a link from its source to its target. A `Graph` counts as
the digraph with both directions of each edge, and its scores equal that digraph's
exactly. Every link counts, as in NetworkX's `pagerank` on a multigraph, rather than the
simple-graph view of the distance measures:

- parallel edges count once each, so a node sends twice the share along a doubled edge;
- a self-loop is one link from its node back to it, in a `Graph` too, so it adds one to
  the node's out-degree and returns that share to the node.

`Links::arcs` lists the links this way.

## The algorithm

Power iteration, as Gleich surveys it (Fast parallel PageRank: a linear system approach,
2004). It starts from the uniform vector and replaces x with
T(x) = αPᵀx + (1−α)v. Each step pulls: a node sums the shares x[u]/deg(u) over the tails
u of its in-links in ascending order of u, and every other sum runs over the nodes in id
order, so the result is a function of the input. The solve first copies the tails into
one buffer, and a step takes O(n + m) time.

Before each step it computes the residual r = ‖x − T(x)‖₁, and it returns x, not T(x),
so that r is the residual of the returned scores. The iteration count is the number of
steps taken.

## The certificate and the checker

Pᵀ does not increase the 1-norm of a vector, so x − x* = αPᵀ(x − x*) + (x − T(x)) gives
‖x − x*‖₁ ≤ r/(1−α), whether or not the solve converged. That is `error_bound`.

`Links::check_pagerank` requires valid options, one finite score per node, finite
residual and error claims and a finite rounding allowance. It requires a residual
recomputed from the definition at most the claimed one, and an error bound at least the
claimed residual over 1 − α. It recomputes the residual by pushing each link's share
along `Links::arcs`, in another order than the solve, so it allows 8 (n + m) ε max(1, ‖x‖₁)
for rounding, with ε the machine epsilon. Each failure is a named `PageRankViolation`.

## The oracle

`campion_network::brute_force::pagerank` solves (I − αPᵀ)x = (1−α)v directly by Gaussian
elimination with partial pivoting, with P built from `Links::arcs`. The matrix is
diagonally dominant by columns, so the solve is stable. It takes O(n³) time and O(n²)
space, so it serves small graphs only. The tests compare the solve with it within the
error bound on generated graphs and digraphs with dangling nodes, self-loops and parallel
edges, under each dangling policy and with random personalisations.

## Command line

```sh
cargo run --release -p campion-cli -- network pagerank crates/campion-network/tests/fixtures/linked-pages.dimacs --alpha 0.5 --dangling uniform
```

```text
status: Feasible
summary: 21
scores: 0.17647058823549217 0.23529411764804198 0.23529411764603228 0.17647058823649703 0.17647058823393663
residual: 4.694994393261709e-12
error bound: 9.389988786523418e-12
converged: true
```

`campion network pagerank` reads a DIMACS `p sp` file as a digraph. Any other file is a
graph, in the layouts of `campion network diameter`: a DIMACS `p edge` file, a whitespace
edge list, a Matrix Market coordinate file or a METIS graph, which may be compressed as
`.gz`, `.xz` or `.zst`. The command ignores any weights.

- `--alpha` sets α, by default 0.85.
- `--dangling personalisation` or `--dangling uniform` sets the dangling policy, by
  default `personalisation`.
- `--personalise NODES` jumps only to these nodes, numbered from one and separated by
  commas, with equal shares. An edge list's nodes are its ids in ascending order.

The `summary` line is the iteration count, the `scores` line each node's score, counted from
zero, and then come the residual, the error bound and whether the scores converged. Here five pages with a self-loop, a
doubled link and a page without out-links have the exact scores 3/17, 4/17, 4/17, 3/17
and 3/17, within the error bound.

`--json` prints the run record instead, whose certificate holds `scores`, `residual`,
`error_bound` and `converged`. The iteration count is a summary, so the record's
`cost_role` is `summary` and its status is feasible whether the scores converged or the
iteration limit stopped them; `converged` tells the two apart, and both exit with code 0. An instance that
cannot be read, invalid options and a personalised node outside the graph print an error
and exit with code 1. `statistics.nodes` is zero, and `--help` lists the exit codes.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`network` feature.

```rust
use campion_graph::Digraph;
use campion_network::pagerank::{self, Dangling, Links, PageRankWorkspace};

// Five pages, with a self-loop on page 2, a doubled link 0 -> 3 and a page 4 without
// out-links.
let digraph = Digraph::from_edges(5, &[0, 1, 2, 2, 0, 0, 3, 1], &[1, 2, 0, 2, 3, 3, 1, 4])?;
let links = Links::from(&digraph);
let options = pagerank::Options { alpha: 0.5, dangling: Dangling::Uniform, ..pagerank::Options::default() };

let found = pagerank::solve(links, &options)?;
let exact = [3.0, 4.0, 4.0, 3.0, 3.0].map(|count| count / 17.0);
let error: f64 = found.scores.iter().zip(exact).map(|(score, exact)| (score - exact).abs()).sum();
assert!(found.converged && error <= found.error_bound);
assert_eq!(links.check_pagerank(&options, &found), Ok(()));

// Personalised to page 0, with the default dangling policy, which follows the jumps.
let weights = [1.0, 0.0, 0.0, 0.0, 0.0];
let personalised = pagerank::Options { personalisation: Some(&weights), ..pagerank::Options::default() };
// A workspace keeps its buffers, so a repeated solve allocates nothing.
let mut workspace = PageRankWorkspace::new();
assert!(workspace.solve(links, &personalised)?.scores[0] > found.scores[0]);
```

## Python

`campion.network.pagerank` takes a `campion.graph.Graph` or `Digraph` and the keyword
arguments `alpha`, `personalisation`, `dangling` (`"personalisation"` or `"uniform"`),
`tolerance` and `max_iterations`, with Rust's defaults. A graph passes in as it is, without
being copied, so one graph serves the distance measures and PageRank alike. A solve that
reaches `max_iterations` is a result, as in Rust, with `converged` false and its
`residual`, `error_bound` and `iterations`:

```python
from fractions import Fraction

from campion import graph, network

# A four-cycle 0-1-2-3 with the chord 0-2, built once for every measure.
square = graph.Graph(4, [0, 1, 2, 3, 0], [1, 2, 3, 0, 2])

print(network.diameter(square).length)
print(network.closeness(square).per_node == (1, Fraction(3, 4), 1, Fraction(3, 4)))

ranked = network.pagerank(square)
print(ranked.converged, ranked.iterations, ranked.scores.round(4))

# Three steps are not enough: the result says so, with its residual and bound.
stopped = network.pagerank(square, max_iterations=3)
print(stopped.converged, stopped.iterations, round(stopped.residual, 4), round(stopped.error_bound, 4))
```

```text
2
True
True 44 [0.2952 0.2048 0.2952 0.2048]
False 3 0.0516 0.3437
```

The error bound holds whether or not the solve converged. `personalisation` is converted to
`float64`. Options that Rust refuses raise `ValueError`. PageRank counts every link, as
[the multigraph example](network-diameter.md#parallel-edges-and-self-loops-in-python)
shows. Python has no checker. The solve releases the GIL.

## C++

`campion::network::PageRankWorkspace` takes a `campion::graph::Graph` or `Digraph`,
`PageRankOptions` and an optional personalisation, one `double` weight per node.
`PageRankOptions` holds `alpha`, `dangling`, `Dangling::Personalisation` or
`Dangling::Uniform`, `tolerance` and `max_iterations`, and
`PageRankOptions::defaults()` gives Rust's defaults. Its `solve` returns `PageRank`, with
`scores()`, `iterations()`, `residual()`, `error_bound()` and `converged()`.

A graph passes in as it is, so one graph serves the distance measures and PageRank alike,
and one workspace serves every PageRank solve. A solve that reaches `max_iterations` is a
result, as in Rust, with `converged()` false and its residual, error bound and iteration
count:

```cpp
#include <campion/graph/Graph.hpp>
#include <campion/network/Closeness.hpp>
#include <campion/network/ClosenessWorkspace.hpp>
#include <campion/network/Diameter.hpp>
#include <campion/network/DiameterWorkspace.hpp>
#include <campion/network/PageRank.hpp>
#include <campion/network/PageRankOptions.hpp>
#include <campion/network/PageRankWorkspace.hpp>

namespace graph = campion::graph;
namespace network = campion::network;

// A four-cycle 0-1-2-3 with the chord 0-2, built once for every measure.
const std::array<uint32_t, 5> sources{0, 1, 2, 3, 0};
const std::array<uint32_t, 5> targets{1, 2, 3, 0, 2};
auto square = graph::Graph::create(4, sources, targets).ok().value();

auto diameter = network::DiameterWorkspace::create()->solve(*square, std::nullopt).ok().value();
// diameter->length() is 2.
auto closeness = network::ClosenessWorkspace::create()->solve(*square, std::nullopt).ok().value();
// closeness->numerators() is 1, 3, 1, 3 and closeness->denominators() is 1, 4, 1, 4.

auto ranking = network::PageRankWorkspace::create();
auto options = network::PageRankOptions::defaults();
auto ranked = ranking->solve(*square, options, std::nullopt).ok().value();
// ranked->converged() is true after 44 iterations, with scores of about 0.2952, 0.2048,
// 0.2952 and 0.2048.

// Three steps are not enough: the result says so, with its residual and bound.
options.max_iterations = 3;
auto stopped = ranking->solve(*square, options, std::nullopt).ok().value();
// stopped->converged() is false, stopped->iterations() is 3, stopped->residual() is
// about 0.0516 and stopped->error_bound() about 0.3437.
```

The error bound holds whether or not the solve converged. Options that Rust refuses,
including a personalisation without one non-negative weight per node summing to one,
return `NetworkError::InvalidOption`. PageRank counts every link, as
[the multigraph example](network-diameter.md#parallel-edges-and-self-loops-in-c) shows.
C++ has no checker.

## Benchmarks

`benchmarks/network-pagerank.toml` holds a dense random graph of 16 nodes and a ring of
800 cliques of five nodes, which are undirected, and random digraphs of 40 and 5,000 nodes
with nodes without out-links. The recorded cost is the iteration count, and the known
counts are regression values, the solver's own. The manifest test confirms each residual
with `Links::check_pagerank`, and compares the two smallest entries with the dense oracle.
To run it:

```sh
just bench benchmarks/network-pagerank.toml > target/network-pagerank.jsonl
```

`benchmarks/network-pagerank-public.toml` runs PageRank with the default options on the
public SNAP graphs of `benchmarks/network-diameter-public.toml`: the largest connected
components of `ca-GrQc` and `ca-HepTh`, extracted by a `largest_component` source, and the
whole `facebook_combined` graph. [Diameter](network-diameter.md#benchmarks) describes the
files and the extraction. Each graph is undirected and is read as its links, so every
edge SNAP lists counts, and the collaboration networks list each collaboration from both
ends. The iteration count is a summary of the run rather than a ranked result, so the
manifest holds no known values. It fetches, so no test runs it:

```sh
just bench benchmarks/network-pagerank-public.toml > target/network-pagerank-public.jsonl
```

`just crosscheck` compares each score vector with NetworkX's `pagerank` on the multigraph,
with the default options, with uniform dangling, with α = 0.5 and personalised to node 1.
The 1-norm distance must be within Campion's error bound plus NetworkX's, which follows
from its stopping rule at a tolerance of 1e-10 per node.

## Measured results

These figures come from `benchmarks/network-pagerank.toml`, which has a 60-second time limit.
They were measured at commit `c0c63321` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with no contradiction of a known value. The time is that of
the solve alone, from one run of each entry. To reproduce them, run the commands under
[Benchmarks](#benchmarks) from a clean checkout. The output is evidence, so it is not
committed.

| Instance | Iterations | Microseconds |
|---|---:|---:|
| `gnm-16-1.dimacs` | 25 | 7.917 |
| `directed-gnm-40-1.dimacs` | 46 | 12.250 |
| `ring-of-cliques-800x5-1.dimacs` | 49 | 2,009.833 |
| `directed-gnm-5000-1.dimacs` | 34 | 1,451.833 |

### Public graphs

These figures come from `benchmarks/network-pagerank-public.toml`, which has a 60-second
time limit. They were measured with the change that added this manifest, on top of
commit `261e875e`, built with rustc 1.98.1, on the same Apple M1 Max, in five
interleaved rounds with the public diameter, Louvain and Leiden manifests. The machine's
one-minute load average was between 145 and 156, so they were measured under load, and
absolute times may be high. Every round gave the same scores and iteration count, and
every run converged. The time is that of the solve alone, the median and the range over
the five rounds. Nodes and edges are those of the simple graph.

| Instance | Nodes | Edges | Iterations | Residual | Error bound | Median µs | Range µs |
|---|---:|---:|---:|---:|---:|---:|---:|
| `ca-GrQc-largest-component.dimacs` | 4,158 | 13,422 | 78 | 4.03e-9 | 2.69e-8 | 5,538.8 | 5,481.2–5,593.2 |
| `ca-HepTh-largest-component.dimacs` | 8,638 | 24,806 | 67 | 7.91e-9 | 5.27e-8 | 9,862.4 | 9,712.3–14,143.4 |
| `facebook_combined.txt.gz` | 4,039 | 88,234 | 77 | 3.54e-9 | 2.36e-8 | 13,927.0 | 13,846.1–14,171.8 |

The solve stops once the residual is at most n · 10⁻¹², so the iteration count follows
from the graph and the tolerance; it is reported, not ranked.
