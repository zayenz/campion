# HITS hubs and authorities

Maturity: preview. The module is `campion_network::hits`, which is its final path, and its
id in run records and `algorithms.toml` is `network.hits`. The facade reaches it as
`campion::network::hits`, with the `network` feature, which is on by default. Python
reaches it as `campion.network.hits`. C++ reaches it through
`campion::network::HitsWorkspace`.

## What it does

Kleinberg's hubs and authorities reinforce each other: a node is a good authority when
good hubs link to it, and a good hub when it links to good authorities. For the
adjacency matrix A, the authorities a are the principal eigenvector of AᵀA and the hubs
h that of AAᵀ, for their common largest eigenvalue λ, the square of A's largest singular
value. So h ∝ Aa and a ∝ Aᵀh. Each vector is non-negative and normalised to sum 1, as
NetworkX's `hits` does.

- `hits::solve` takes the `Links` of a `Graph` or `Digraph` and `hits::Options`, and
  returns a `Hits`: `hubs` and `authorities`, one score per node each, `eigenvalue`,
  `hub_residual`, `authority_residual` and `iterations`.
- `Links::check_hits` recomputes both residuals from the input and the scores alone, and
  confirms that each vector is non-negative and sums to 1.
- `hits::HitsWorkspace` solves like `solve`, and keeps its buffers between solves, so a
  warm workspace repeats a solve on a graph with no more nodes and arcs without
  allocating.

`hits::Options` holds:

- `tolerance`, by default 1e-12: the solve stops once every block's residual, for its
  unit vector, is at most its eigenvalue times it;
- `max_iterations`, by default 10,000.

A negative tolerance is `HitsError::Tolerance`. If a residual is still above the
tolerance after the iteration limit, the solve returns `HitsError::NotConverged` with
the iteration count and the largest residual, so an unconverged run never passes as a
result. An empty graph gives empty vectors after zero iterations.

## Uniqueness

The hubs and authorities are unique only when λ is a simple eigenvalue. AᵀA is block
diagonal: two authorities share a block when a chain of authorities joins them in which
each two consecutive ones have an in-arc from the same hub. By the Perron-Frobenius
theorem the largest eigenvalue of each block is simple, with a positive eigenvector, so
λ is simple exactly when one block's largest eigenvalue exceeds every other block's. The
authorities are then that block's eigenvector, zero elsewhere, and the hubs are Aa, zero
on every node that links to no authority of the block.

The policy follows from this:

- When the two largest block eigenvalues are tied, within their residuals and 1e-9 λ for
  rounding, the solve returns `HitsError::NotUnique`, since any mix of the tied blocks'
  eigenvectors would do. NetworkX returns one such mix, which depends on its start.
- Every connected bipartite graph is such a graph: its two sides form two blocks with the
  same eigenvalue. A star, a path, an even cycle and a grid all give `NotUnique`, and so
  do two separate copies of one digraph.
- A graph with nodes but no arcs gives `HitsError::NoArcs`, since every vector is then an
  eigenvector of λ = 0.

## Graph semantics

A counts links as PageRank does, by `Links::arcs`. A digraph's edge is an arc from its
source to its target, and a graph's edge an arc each way. A[u][v] is the number of arcs
u → v, so a doubled edge weighs two, and a self-loop adds one to its node's own entry, in
a graph too. This is the matrix of NetworkX's `hits` on the simple graph or digraph
whose edges weigh their multiplicity. On a graph A is symmetric, so the hubs equal the
authorities.

## The algorithm

The solve indexes the arcs into each node, as PageRank does, and reverses that index to
get the arcs out of each node. It finds the blocks by a search that alternates between
authorities and the hubs that link to them, and then runs power iteration on every block
at once, from the vector of ones on every node with an in-arc. A step replaces each
block's part x of the authorities with AᵀAx / ‖AᵀAx‖₂, computed as Aᵀ(Ax). Every iterate
is positive on the blocks, since each diagonal entry of AᵀA is positive there, which
also keeps the iteration from oscillating. Each product pulls along a node's arcs in
ascending order of the other end, and every other sum runs over the nodes in id order,
so the result is a function of the input. A step takes O(n + m) time, and the error of a
block shrinks by the ratio of its two largest eigenvalues per step.

## The residuals

Before each step the solve takes every block's Rayleigh quotient λ = xᵀAᵀAx / xᵀx and its
residual ‖AᵀAx − λx‖₂ / ‖x‖₂, which bounds the distance from λ to an eigenvalue of the
block. It stops when every block's residual is at most the tolerance times its λ,
applies the policy, and returns the principal block's authorities with h = Aa, each
normalised to sum 1. The iteration count is the number of steps taken, and it is the
recorded cost.

The result reports ‖AᵀAa − λa‖₂ and ‖AAᵀh − λh‖₂ for the returned vectors and the
principal block's λ. They bound the vectors' error only together with the gap between λ
and the next eigenvalue, which the solve does not know, so the result claims no distance
from the exact vectors. `Links::check_hits` recomputes both with
`campion_network::brute_force::hits_residuals`, which pushes each arc along
`Links::arcs`, in another order than the solve. It allows 4 (d + 4) ε (λ ‖x‖₂ + r) for
rounding, for the sum d of the largest in- and out-degree, the machine epsilon ε, the
vector x and its claimed residual r. It does not confirm that λ is the largest
eigenvalue, or a simple one.

## The oracle

`campion_network::brute_force::hits` builds the dense matrices AᵀA and AAᵀ from
`Links::arcs`, finds their eigenvalues by the cyclic Jacobi algorithm, and returns the
eigenvectors of the largest, each normalised to sum 1, with λ and the gap below it. Like
the solve, it calls two eigenvalues equal within 1e-9 λ and returns `NotUnique` then. It
takes O(n³) time per sweep and O(n²) space, so it serves small graphs only.

The tests compare the solve with it on generated graphs and digraphs of up to ten nodes
with self-loops and parallel edges, with room for 100,000 steps. When the gap below λ is
at least 1e-3 λ, the largest entry of either difference must be within 1e-9. A heavy
parallel edge can make a graph nearly bipartite, with a smaller gap: the solve may then
stop unconverged, and otherwise must be within twice its residual over the gap. Both
must agree on every error. Relabelling the nodes permutes both vectors within twice
1e-9.

## Command line

```sh
cargo run --release -p campion-cli -- network hits crates/campion-network/tests/fixtures/linked-pages.dimacs
```

```text
status: Feasible
summary: 14
hubs: 0.8090169943748241 0 0 0.19098300562517595 0
authorities: 0 0.3819660112503519 0 0.6180339887496482 0
eigenvalue: 5.23606797749979
hub residual: 6.635433274082245e-13
authority residual: 1.518466280888582e-12
```

`campion network hits` reads a graph file as `campion network pagerank` does: a DIMACS
`p sp` file is a digraph, and any other file, in the layouts of
`campion network diameter`, a graph whose edges link both ways. Files may be compressed
as `.gz`, `.xz` or `.zst`, and the command ignores any weights.

The `summary` line is the iteration count, then come the hubs and the authorities on one
line each, counted from zero, their eigenvalue and both residuals. Here page 1 links to
page 2 once and to page 4 twice, and page 4 links to page 2. Pages 2 and 4 form the
principal block of authorities, with pages 1 and 4 as their hubs, so every other score
is zero.

`--json` prints the run record instead, whose certificate holds `hubs`, `authorities`,
`eigenvalue`, `hub_residual` and `authority_residual`. The iteration count is a summary,
so the status is feasible, with exit code 0. An instance that cannot be read, a graph whose hubs and authorities are not
unique, a graph without arcs and an iteration that does not converge print an error and
exit with code 1. `statistics.nodes` is zero, and `--help` lists the exit codes.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`network` feature.

```rust
use campion_graph::Digraph;
use campion_network::hits::{self, HitsError, HitsWorkspace};
use campion_network::pagerank::Links;

// Nodes 0 and 1 both link to 2 and 3, and node 1 also to 4.
let digraph = Digraph::from_edges(5, &[0, 0, 1, 1, 1], &[2, 3, 2, 3, 4])?;
let links = Links::from(&digraph);
let options = hits::Options::default();

let found = hits::solve(links, &options)?;
assert!(found.hubs[1] > found.hubs[0] && found.authorities[2] > found.authorities[4]);
assert_eq!(links.check_hits(&found), Ok(()));

// Two separate arcs tie, so their scores are not unique.
let tied = Digraph::from_edges(4, &[0, 2], &[1, 3])?;
assert_eq!(hits::solve((&tied).into(), &options), Err(HitsError::NotUnique));

// A workspace keeps its buffers, so a repeated solve allocates nothing.
let mut workspace = HitsWorkspace::new();
assert_eq!(workspace.solve(links, &options)?.hubs, found.hubs);
```

## Python

`campion.network.hits` takes a `campion.graph.Graph` or `Digraph` and the keyword arguments
`tolerance` and `max_iterations`, and returns `hubs`, `authorities`, `eigenvalue`,
`hub_residual`, `authority_residual` and `iterations`. This is the digraph of the Rust
example:

```python
from campion import graph, network

# Nodes 0 and 1 both link to 2 and 3, and node 1 also to 4.
links = graph.Digraph(5, [0, 0, 1, 1, 1], [2, 3, 2, 3, 4])

found = network.hits(links)
print(found.hubs.round(4))
print(found.authorities.round(4))
```

```text
[0.4384 0.5616 0.     0.     0.    ]
[0.     0.     0.3904 0.3904 0.2192]
```

Rust reports a solve that reaches `max_iterations` as an error, so Python raises
`campion.network.NotConvergedError`, a subclass of `RuntimeError`. Scores that are not
unique, as on a star, and a negative tolerance raise `ValueError`. The solve releases the
GIL.

## C++

`campion::network::HitsWorkspace` takes a `campion::graph::Graph` or `Digraph` and
`HitsOptions`, `tolerance` and `max_iterations`, whose `defaults()` are Rust's. Its
`solve` returns `Hits`, with `hubs()`, `authorities()`, `eigenvalue()`,
`hub_residual()`, `authority_residual()` and `iterations()`. This is the digraph of the
Rust example:

```cpp
#include <campion/graph/Digraph.hpp>
#include <campion/network/Hits.hpp>
#include <campion/network/HitsOptions.hpp>
#include <campion/network/HitsWorkspace.hpp>

namespace graph = campion::graph;
namespace network = campion::network;

// Nodes 0 and 1 both link to 2 and 3, and node 1 also to 4.
const std::array<uint32_t, 5> sources{0, 0, 1, 1, 1};
const std::array<uint32_t, 5> targets{2, 3, 2, 3, 4};

auto links = graph::Digraph::create(5, sources, targets).ok().value();
auto found = network::HitsWorkspace::create()->solve(*links, network::HitsOptions::defaults()).ok().value();
// found->hubs() is about 0.4384, 0.5616, 0, 0, 0, and found->authorities() about
// 0, 0, 0.3904, 0.3904, 0.2192.
```

Rust reports a solve that reaches `max_iterations` as an error, so C++ returns
`NetworkError::NotConverged`. Scores that are not unique, as on a star, return
`NotUnique`, and a negative tolerance `InvalidOption`.

## Benchmarks

`benchmarks/network-hits.toml` holds a dense random graph of 16 nodes and a random graph
of 2,000 nodes with 20 neighbours per node on average, from the eigenvector manifest, and
random digraphs of 40 and 5,000 nodes with two arcs per node on average, from the
PageRank manifest. None is bipartite, so each has unique hubs and authorities. The
recorded cost is the iteration count, and the known counts are regression values, the
solver's own. The manifest test checks each result with `Links::check_hits` and compares
the two smallest with the dense oracle. To run it:

```sh
just bench benchmarks/network-hits.toml > target/network-hits.jsonl
```

`just crosscheck` compares the hubs and the authorities with NetworkX's `hits` on the
simple graph or digraph weighted by multiplicity. NetworkX stops when a step moves its
hubs, scaled to a largest entry of 1, by less than 1e-11 in the 1-norm, and the largest
entry of either difference must be within 1e-9.

## Measured results

These figures come from `benchmarks/network-hits.toml`, which has a 60-second time limit.
They were measured at commit `c0c63321` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with no contradiction of a known value. The time is that of
the solve alone, from one run of each entry. To reproduce them, run the commands under
[Benchmarks](#benchmarks) from a clean checkout. The output is evidence, so it is not
committed.

| Instance | Iterations | Microseconds |
|---|---:|---:|
| `gnm-16-1.dimacs` | 14 | 58.208 |
| `directed-gnm-40-1.dimacs` | 56 | 40.000 |
| `gnm-2000-20000-1.dimacs` | 14 | 1,809.333 |
| `directed-gnm-5000-1.dimacs` | 1065 | 106,326.667 |
