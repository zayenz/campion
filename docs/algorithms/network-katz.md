# Katz centrality

Maturity: preview. The module is `campion_network::katz`, which is its final path, and its
id in run records and `algorithms.toml` is `network.katz`. The facade reaches it as
`campion::network::katz`, with the `network` feature, which is on by default. Python
reaches it as `campion.network.katz`. C++ reaches it through
`campion::network::KatzWorkspace`.

## What it does

The Katz centrality, unnormalised, is the vector x with x = αAᵀx + β1, for the adjacency
matrix A, an attenuation α ≥ 0 and a base score β. So x[v] = α Σ x[u] + β over the arcs
u → v: a node is central when central nodes link to it. When α ρ(A) < 1, for the
spectral radius ρ(A), the centrality exists, is unique and equals β Σₖ (αAᵀ)ᵏ 1, which
counts the walks into each node, attenuated by α per step.

- `katz::solve` takes the `Links` of a `Graph` or `Digraph` and `katz::Options`, and
  returns a `Katz`: `scores`, one per node, `iterations`, `residual` and `error_bound`.
- `Links::check_katz` recomputes the residual from the input and the scores alone, and
  confirms the error bound.
- `katz::KatzWorkspace` solves like `solve`, and keeps its buffers between solves, so a
  warm workspace repeats a solve on a graph with no more nodes and arcs without
  allocating.

`katz::Options` holds:

- `alpha`, by default 0.1, as in NetworkX;
- `beta`, by default 1;
- `tolerance`, by default 1e-12: the solve stops once the residual is at most the
  largest score's magnitude times it;
- `max_iterations`, by default 1000.

A negative or non-finite α, a non-finite β and a negative tolerance are errors, each a
named `KatzError`: `Alpha`, `Beta` and `Tolerance`. If the residual is still above the
tolerance after the iteration limit, the solve returns `KatzError::NotConverged` with the
iteration count and the residual, since α may be at least 1/ρ(A), where the centrality
does not exist. An empty graph gives an empty vector after zero iterations, and a graph
without arcs gives β1 after zero iterations, for every α.

## Graph semantics

A counts links as PageRank does, by `Links::arcs`. A digraph's edge is an arc from its
source to its target, and a graph's edge an arc each way. A[u][v] is the number of arcs
u → v, so a doubled edge weighs two, and a self-loop adds one to its node's own entry, in
a graph too. This is the matrix of NetworkX's `katz_centrality` on the simple graph or
digraph whose edges weigh their multiplicity. The in-degree d of a node counts its arcs
the same way.

## The algorithm

The solve starts from x = β1 and replaces x with T(x) = αAᵀx + β1. Each step pulls x
along the arcs into each node, in ascending order of tail, through the same contiguous
index of in-arcs as PageRank, so the result is a function of the input. A step takes
O(n + m) time. The error shrinks by about α ρ(A) per step.

## The convergence condition and the residual

Before each step the solve computes the affine residual r = ‖x − T(x)‖∞. It stops when r
is at most the tolerance times ‖x‖∞, and returns x, not T(x), so the residual belongs to
the returned vector. The iteration count is the number of steps taken, and it is the
recorded cost.

‖Aᵀ‖∞ is the largest in-degree d, so x − x* = αAᵀ(x − x*) + (x − T(x)) gives
‖x − x*‖∞ ≤ r/(1 − αd) when αd < 1. That condition guarantees convergence from any
start, and `error_bound` is then that bound. When αd ≥ 1 the iteration may still
converge, as long as α ρ(A) < 1, but no bound follows from the residual, and
`error_bound` is `None`. On a star with three leaves, d = 3 and ρ(A) = √3, so α = 1/2
converges without a bound and α = 0.6 does not converge.

`Links::check_katz` recomputes r with `campion_network::brute_force::katz_residual`, which
pushes each arc along `Links::arcs`, in another order than the solve. It allows
4 (d + 2) ε ((1 + αd) ‖x‖∞ + |β|) for rounding, for the machine epsilon ε, and requires
the bound when αd < 1 and its absence otherwise.

## The oracle

`campion_network::brute_force::katz` builds the dense system (I − αAᵀ)x = β1 from
`Links::arcs` and solves it by Gaussian elimination with partial pivoting. It takes
O(n³) time and O(n²) space, so it serves small graphs only, and it needs a non-singular
system, as α ρ(A) < 1 gives. The tests compare the solve with it on generated graphs and
digraphs of up to ten nodes with self-loops and parallel edges, with α below 0.9/d: the
largest entry of the difference must be within 1e-9 times the largest score or 1, and
within the error bound. Relabelling the nodes permutes the vector within twice that.

## Command line

```sh
cargo run --release -p campion-cli -- network katz crates/campion-network/tests/fixtures/linked-pages.dimacs --alpha 0.2
```

```text
status: Feasible
summary: 25
scores: 1.3286004056784193 1.5720081135888948 1.6430020283956788 1.5314401622705374 1.3144016227172592
residual: 1.2359002710127243e-12
error bound: 2.0598337850212074e-12
```

`campion network katz` reads a graph file as `campion network pagerank` does: a DIMACS
`p sp` file is a digraph, and any other file, in the layouts of
`campion network diameter`, a graph whose edges link both ways. Files may be compressed
as `.gz`, `.xz` or `.zst`, and the command ignores any weights. `--alpha` sets α, by
default 0.1, and `--beta` sets β, by default 1.

The `summary` line is the iteration count, the `scores` line each node's centrality,
counted from zero, and then come the residual and the error bound, or `none` when α times
the largest in-degree is at least 1. Here the largest in-degree is 2, so α = 0.2 gives
the bound r/0.6.

`--json` prints the run record instead, whose certificate holds `scores`, `residual` and
`error_bound`, which is `null` without a bound. The iteration count is a summary, so the
status is feasible, with exit code 0.
An instance that cannot be read, an invalid α or β and an iteration that does not
converge print an error and exit with code 1. `statistics.nodes` is zero, and `--help`
lists the exit codes.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`network` feature.

```rust
use campion_graph::Digraph;
use campion_network::katz::{self, KatzWorkspace};
use campion_network::pagerank::Links;

// A path 0 -> 1 -> 2 with α = 1/2 and β = 1, whose exact centrality is (1, 1.5, 1.75).
let path = Digraph::from_edges(3, &[0, 1], &[1, 2])?;
let links = Links::from(&path);
let options = katz::Options { alpha: 0.5, ..katz::Options::default() };

let found = katz::solve(links, &options)?;
assert!((found.scores[2] - 1.75).abs() <= found.error_bound.unwrap());
assert_eq!(links.check_katz(&options, &found), Ok(()));

// A workspace keeps its buffers, so a repeated solve allocates nothing.
let mut workspace = KatzWorkspace::new();
assert_eq!(workspace.solve(links, &options)?.scores, found.scores);
```

## Python

`campion.network.katz` takes a `campion.graph.Graph` or `Digraph` and the keyword arguments
`alpha`, `beta`, `tolerance` and `max_iterations`, and returns `scores`, `iterations`,
`residual` and `error_bound`, which is `None` where Rust's is:

```python
from campion import graph, network

# A path 0 -> 1 -> 2: node 1 gets β + αβ, and node 2 gets β + α(β + αβ).
path = graph.Digraph(3, [0, 1], [1, 2])

found = network.katz(path, alpha=0.5)
print(found.scores, found.error_bound is not None)

# On a star with alpha 0.6 the centrality does not exist.
star = graph.Graph(4, [0, 0, 0], [1, 2, 3])
try:
    network.katz(star, alpha=0.6)
except network.NotConvergedError as error:
    print(type(error).__name__)
```

```text
[1.   1.5  1.75] True
NotConvergedError
```

Rust reports a solve that reaches `max_iterations` as an error, so Python raises
`campion.network.NotConvergedError`, a subclass of `RuntimeError`, with the iteration count
and the residual in its message. Invalid options raise `ValueError`. The solve releases the
GIL.

## C++

`campion::network::KatzWorkspace` takes a `campion::graph::Graph` or `Digraph` and
`KatzOptions`, `alpha`, `beta`, `tolerance` and `max_iterations`, whose `defaults()` are
Rust's. Its `solve` returns `Katz`, with `scores()`, `iterations()`, `residual()` and
`error_bound()`, an empty optional where Rust's is `None`:

```cpp
#include <campion/graph/Digraph.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/network/Katz.hpp>
#include <campion/network/KatzOptions.hpp>
#include <campion/network/KatzWorkspace.hpp>
#include <campion/network/NetworkError.hpp>

namespace graph = campion::graph;
namespace network = campion::network;

// A path 0 -> 1 -> 2: node 1 gets β + αβ, and node 2 gets β + α(β + αβ).
const std::array<uint32_t, 2> sources{0, 1};
const std::array<uint32_t, 2> targets{1, 2};
auto path = graph::Digraph::create(3, sources, targets).ok().value();

auto workspace = network::KatzWorkspace::create();
auto options = network::KatzOptions::defaults();
options.alpha = 0.5;
auto found = workspace->solve(*path, options).ok().value();
// found->scores() is 1, 1.5, 1.75, and found->error_bound() holds a value.

// On a star with alpha 0.6 the centrality does not exist.
const std::array<uint32_t, 3> star_sources{0, 0, 0};
const std::array<uint32_t, 3> star_targets{1, 2, 3};
auto star = graph::Graph::create(4, star_sources, star_targets).ok().value();
options.alpha = 0.6;
auto error = workspace->solve(*star, options).err();
// error is network::NetworkError::NotConverged.
```

Rust reports a solve that reaches `max_iterations` as an error, so C++ returns
`NetworkError::NotConverged`. Invalid options return `InvalidOption`.

## Benchmarks

`benchmarks/network-katz.toml` holds the PageRank manifest's files: a dense random graph
of 16 nodes, a ring of 800 cliques of five nodes, and random digraphs of 40 and 5,000
nodes with two arcs per node on average. On the dense graph and the larger digraph, α
times the largest in-degree is at least 1, so they converge without an error bound. The
recorded cost is the iteration count, and the known counts are regression values, the
solver's own. The manifest test checks each result with `Links::check_katz` and compares
the two smallest with the dense solve. To run it:

```sh
just bench benchmarks/network-katz.toml > target/network-katz.jsonl
```

`just crosscheck` compares each vector with NetworkX's
`katz_centrality(..., normalized=False)` on the simple graph or digraph weighted by
multiplicity, at a tolerance of 1e-13 per node. The largest entry of the difference must
be within 1e-9 times the largest score or 1, whichever is larger.

## Measured results

These figures come from `benchmarks/network-katz.toml`, which has a 60-second time limit.
They were measured at commit `c0c63321` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with no contradiction of a known value. The time is that of
the solve alone, from one run of each entry. To reproduce them, run the commands under
[Benchmarks](#benchmarks) from a clean checkout. The output is evidence, so it is not
committed.

| Instance | Iterations | Microseconds |
|---|---:|---:|
| `gnm-16-1.dimacs` | 175 | 34.083 |
| `directed-gnm-40-1.dimacs` | 17 | 6.792 |
| `ring-of-cliques-800x5-1.dimacs` | 39 | 1,212.750 |
| `directed-gnm-5000-1.dimacs` | 17 | 551.625 |
