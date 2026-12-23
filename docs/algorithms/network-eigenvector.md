# Eigenvector centrality

Maturity: preview. The module is `campion_network::eigenvector`, which is its final path,
and its id in run records and `algorithms.toml` is `network.eigenvector`. The facade
reaches it as `campion::network::eigenvector`, with the `network` feature, which is on by
default. Python reaches it as `campion.network.eigenvector`. C++ reaches it through
`campion::network::EigenvectorWorkspace`.

## What it does

The eigenvector centrality of a connected graph with adjacency matrix A is the vector x
with Ax = λx for the largest eigenvalue λ of A, x > 0 and ‖x‖₂ = 1. A node is central
when its neighbours are. By the Perron-Frobenius theorem λ is simple and x unique,
because A is non-negative and irreducible.

- `eigenvector::solve` takes the `Links` of a `Graph` and `eigenvector::Options`, and
  returns an `Eigenvector`: `scores`, one per node, `eigenvalue`, `residual`,
  `iterations` and `converged`.
- `Links::check_eigenvector` recomputes the eigenvalue and the residual from the input
  and the scores alone, as [the residual](#the-residual) describes, and returns the
  residual it confirmed.
- `eigenvector::EigenvectorWorkspace` solves like `solve`, and keeps its buffers between
  solves, so a warm workspace repeats a solve on a graph with no more nodes and arcs
  without allocating.

`eigenvector::Options` holds:

- `tolerance`, by default 1e-12: the solve stops once the residual is at most λ times
  it;
- `max_iterations`, by default 10,000.

A digraph, a graph without nodes, a disconnected graph and a negative tolerance are
errors, each a named `EigenvectorError`: `Directed`, `Empty`, `Disconnected` and
`Tolerance`. A disconnected graph's largest eigenvalue may have several eigenvectors, so
its centrality is not defined. A single node has centrality 1, with eigenvalue 0 or the
number of its self-loops. Reaching the iteration limit is not an error: the result
holds the vector with its eigenvalue and residual, and `converged` is false.

## Graph semantics

A counts links as PageRank does, by `Links::arcs`: A[u][v] is the number of edges
between distinct nodes u and v, and A[v][v] the number of self-loops on v. So a doubled
edge weighs two, and a self-loop adds one to its node's own entry. This is the matrix
of NetworkX's `eigenvector_centrality` on the simple graph whose edges weigh their
multiplicity.

## The algorithm

Power iteration on A oscillates on a bipartite graph: its eigenvalue −λ is as large in
magnitude as λ, so the iterates alternate between two vectors, as they do on a star.
The solve iterates on A + I instead, as NetworkX does. Its eigenvalues are those of A
plus one, so λ + 1 is strictly the largest in magnitude, and the eigenvectors are those
of A. It starts from the uniform unit vector and replaces x with
(A + I)x / ‖(A + I)x‖₂. Every iterate is positive, because A + I is non-negative with a
positive diagonal.

Each step pulls Ax along the arcs into each node, in ascending order of tail, through
the same contiguous index of in-arcs as PageRank, and every other sum runs over the
nodes in id order, so the result is a function of the input. A step takes O(n + m) time.
The shift slows convergence: the error shrinks by about (λ₂ + 1)/(λ + 1) per step, for
the second largest eigenvalue λ₂, so a graph with a small spectral gap, such as a long
ring of cliques, takes very many steps.

## The residual

Before each step the solve takes the Rayleigh quotient λ = xᵀAx / xᵀx, the eigenvalue
that minimises ‖Ax − λx‖₂ for x, and that residual r. It returns x with that λ and r, so
the residual belongs to the returned vector. The iteration count is the number of steps
taken.

The residual bounds the vector's error only together with the gap between λ and the
rest of the spectrum, sin θ ≤ r / gap for the angle θ to the exact vector, and the solve
does not know the gap. So the result reports r and claims no distance from the exact
centrality. `campion_network::brute_force::eigenvector_residual` recomputes r from the
definition, pushing each link along `Links::arcs`.

`Links::check_eigenvector` confirms a result without trusting the solve. It requires a
connected graph, one positive score per node and a norm within δ = 4 (n + d + 4) ε of 1,
for n nodes, the largest number d of links into one node and the machine epsilon ε. It
then pushes each link along `Links::arcs` in a loop of its own to get Ax, and requires
the claimed eigenvalue and residual each to be within δ (λ + r) of the Rayleigh quotient
λ and the residual r it recomputed. So it confirms the residual and the normalisation,
and like the solve it claims no error bound on the scores. It ignores `converged` and the
iteration count, so an unconverged result passes or fails on the same terms.

## The oracle

`campion_network::brute_force::eigenvector` builds the dense adjacency matrix from
`Links::arcs` and diagonalises it by cyclic Jacobi rotations, then takes the eigenvector
of the largest eigenvalue, signed to be positive. It takes O(n³) time per sweep and O(n²)
space, so it serves small graphs only, and it gives the same errors as the solve. The
tests compare the solve with it on generated connected multigraphs with self-loops and
parallel edges, and on connected bipartite multigraphs: the vectors must agree within
1e-9 in their largest entry, which the residual of 1e-12 λ gives on these small graphs,
whose gap stays well above 1e-3 λ. Relabelling the nodes permutes the vector within
twice that.

## Command line

```sh
cargo run --release -p campion-cli -- network eigenvector crates/campion-network/tests/fixtures/star.txt
```

```text
status: Feasible
summary: 21
scores: 0.7071067811867323 0.4082482904637563 0.4082482904637563 0.4082482904637563
eigenvalue: 1.7320508075688772
residual: 9.053150870280118e-13
converged: true
```

`campion network eigenvector` reads a graph in the layouts of
`campion network diameter`: a DIMACS `p edge` file, a whitespace edge list, a Matrix
Market coordinate file or a METIS graph, which may be compressed as `.gz`, `.xz` or
`.zst`. The command ignores any weights. A DIMACS `p sp` file is a digraph, which it
refuses.

The `summary` line is the iteration count, the `scores` line each node's centrality,
counted from zero, and then come the eigenvalue, the residual and whether the centrality
converged. Here a star with three
leaves, which is bipartite, has the exact centrality 1/√2 at its centre and 1/√6 at each
leaf, with eigenvalue √3.

`--json` prints the run record instead, whose certificate holds `scores`, `eigenvalue`,
`residual` and `converged`. The iteration count is a summary, so the record's `cost_role`
is `summary` and its status is feasible whether the vector converged or the iteration
limit stopped it; `converged` tells the two apart, and both exit with code 0. An instance that cannot
be read, a digraph, an empty graph and a disconnected graph print an error and exit with
code 1. `statistics.nodes` is zero, and `--help` lists the exit codes.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`network` feature.

```rust
use campion_graph::Graph;
use campion_network::eigenvector::{self, EigenvectorWorkspace};
use campion_network::pagerank::Links;

// A star with centre 0 and three leaves, which is bipartite.
let star = Graph::from_edges(4, &[0, 0, 0], &[1, 2, 3])?;
let options = eigenvector::Options::default();

let found = eigenvector::solve((&star).into(), &options)?;
assert!(found.converged);
assert!((found.eigenvalue - 3_f64.sqrt()).abs() < 1e-9);
assert!((found.scores[0] - 0.5_f64.sqrt()).abs() < 1e-9);
assert!(Links::from(&star).check_eigenvector(&found).is_ok());

// A workspace keeps its buffers, so a repeated solve allocates nothing.
let mut workspace = EigenvectorWorkspace::new();
assert_eq!(workspace.solve((&star).into(), &options)?.scores, found.scores);
```

## Python

`campion.network.eigenvector` takes a `campion.graph.Graph` and the keyword arguments
`tolerance` and `max_iterations`, and returns `scores`, `eigenvalue`, `residual`,
`iterations` and `converged`:

```python
import math

from campion import graph, network

# A star with centre 0 and three leaves, which is bipartite.
star = graph.Graph(4, [0, 0, 0], [1, 2, 3])

found = network.eigenvector(star)
print(found.converged, found.scores.round(4), round(found.eigenvalue, 4))
print(math.isclose(found.scores[0], math.sqrt(0.5)))
```

```text
True [0.7071 0.4082 0.4082 0.4082] 1.7321
True
```

As in Rust, a solve that reaches `max_iterations` is a result with `converged` false. A
graph without nodes, a disconnected graph and a negative tolerance raise `ValueError`, and
a `Digraph` raises `TypeError`. The adjacency matrix counts every link, as
[the multigraph example](network-diameter.md#parallel-edges-and-self-loops-in-python)
shows for PageRank. The solve releases the GIL.

## C++

`campion::network::EigenvectorWorkspace` takes a `campion::graph::Graph` and
`EigenvectorOptions`, `tolerance` and `max_iterations`, whose `defaults()` are Rust's. Its
`solve` returns `Eigenvector`, with `scores()`, `eigenvalue()`, `residual()`,
`iterations()` and `converged()`:

```cpp
#include <campion/graph/Graph.hpp>
#include <campion/network/Eigenvector.hpp>
#include <campion/network/EigenvectorOptions.hpp>
#include <campion/network/EigenvectorWorkspace.hpp>

namespace graph = campion::graph;
namespace network = campion::network;

// A star with centre 0 and three leaves, which is bipartite.
const std::array<uint32_t, 3> sources{0, 0, 0};
const std::array<uint32_t, 3> targets{1, 2, 3};

auto star = graph::Graph::create(4, sources, targets).ok().value();
auto found = network::EigenvectorWorkspace::create()
                 ->solve(*star, network::EigenvectorOptions::defaults())
                 .ok()
                 .value();
// found->converged() is true, found->scores() is about 0.7071, 0.4082, 0.4082, 0.4082,
// and found->eigenvalue() about 1.7321.
```

As in Rust, a solve that reaches `max_iterations` is a result with `converged()` false. A
solve returns `NetworkError::NoNodes` for a graph without nodes, `Disconnected` for a
disconnected graph and `InvalidOption` for a negative tolerance. The adjacency matrix
counts every link, as
[the multigraph example](network-diameter.md#parallel-edges-and-self-loops-in-c) shows for
PageRank.

## Benchmarks

`benchmarks/network-eigenvector.toml` holds a dense random graph of 16 nodes, a random
graph of 2,000 nodes with 20 neighbours per node on average, and random bipartite graphs
of 8 + 8 and 1,000 + 1,000 nodes, all connected. The recorded cost is the iteration
count, and the known counts are regression values, the solver's own. The manifest test
checks each result with `Links::check_eigenvector` and compares the two smallest entries
with the dense oracle. To run it:

```sh
just bench benchmarks/network-eigenvector.toml > target/network-eigenvector.jsonl
```

`just crosscheck` compares each vector with NetworkX's `eigenvector_centrality` on the
simple graph weighted by multiplicity, at a tolerance of 1e-13 per node. The largest
entry of the difference must be within 1e-8.

## Measured results

These figures come from `benchmarks/network-eigenvector.toml`, which has a 60-second time limit.
They were measured at commit `c0c63321` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with no contradiction of a known value. The time is that of
the solve alone, from one run of each entry. To reproduce them, run the commands under
[Benchmarks](#benchmarks) from a clean checkout. The output is evidence, so it is not
committed.

| Instance | Iterations | Microseconds |
|---|---:|---:|
| `gnm-16-1.dimacs` | 26 | 67.416 |
| `bipartite-8x8-40-1.dimacs` | 64 | 10.250 |
| `gnm-2000-20000-1.dimacs` | 29 | 1,565.417 |
| `bipartite-1000x1000-20000-1.dimacs` | 222 | 10,253.542 |
