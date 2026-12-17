# Minimum vertex cover

Maturity: preview. The module is `campion_clique::vertex_cover`, reached through the facade
as `campion::clique::vertex_cover`, and its id in run records is `clique.min_vertex_cover`.
Python reaches it as `campion.clique.min_vertex_cover`, and C++ as
`campion::clique::min_vertex_cover`.

## What it does

`vertex_cover::solve` takes a `campion_graph::Graph` and `campion_core::Limits` and returns
a `Report` whose solution is a minimum vertex cover: its nodes in ascending order, with
their number as the cost, which the solver minimises. Self-loops and parallel edges are
inert. A finished solve is `Optimal`.

## The algorithm

The nodes outside a maximum independent set are a minimum vertex cover, so the solver runs
the [maximum independent set solver](clique-max-independent-set.md), with its degree,
folding, domination and twin rules, Nemhauser-Trotter kernel and maximum clique search on
the complement of each remaining component, and returns the other nodes. It takes graphs whose kernel components
have at most 2048 nodes, and returns `ComponentTooLarge` otherwise.

## Limits

The status, the statistics, the limits and the errors are those of the independent set
solver: one budget of time and search nodes covers the kernel and every component, and
`statistics.nodes` counts the search nodes of all components. A stopped solve is
`Feasible`, and its cover is the nodes outside the independent set found so far, so it is
always a cover. Its bound is the number of nodes less the independent set solver's
[upper bound](clique-max-independent-set.md#limits), a lower bound on the size of a
vertex cover, with the same `DoubleCliqueCover` as its witness. The solve is deterministic, so a node limit stops it at the
same point on every run, and a graph that the kernel decides completely is optimal under
any limit.

## The bound without a search

`vertex_cover::bound` takes a `Graph` and returns the same lower bound and
`DoubleCliqueCover` without the kernel or a search, as a `campion_core::Bound`: the number
of nodes less the bound of
[`independent_set::bound`](clique-max-independent-set.md#the-bound-without-a-search). It
suits a caller that prunes an outer search by the smallest cover a graph could need, or
screens instances before solving them. It costs what that bound costs, O(n + m√n) time
for n nodes and m edges, dominated by one Hopcroft-Karp matching. It takes graphs of any
size and bounds the vertex cover number from below.

## Proof logging

This solver writes no proofs. `campion_clique::proof::solve` returns
`ProofError::Unsupported` for `Problem::MinVertexCover`, and the command line refuses
`--proof` for it. For a proof, solve maximum clique on the complement with the
[maximum clique solver](clique-max-clique.md#proof-logging); the kernel's reductions are
not logged.

## Checking a result

`campion_clique::Instance` implements `campion_core::SolutionChecker`. For
`Problem::MinVertexCover` the checker confirms from the graph alone that the nodes are
distinct and in range and that every edge has an end among them, and recomputes the cost
as their number. It shares no code with the solver.

## The oracle

`campion_clique::brute_force`, the registry entry `clique.brute_force`, tries every set of
nodes of graphs of at most 32 nodes. Tests compare this solver and the independent set
solver with it on G(n, p) graphs of 1 to 16 nodes at edge densities from 0 to 100%, and
check, as a property test, that renaming the nodes keeps the optimum.

## Command line

```sh
cargo run --release -p campion-cli -- clique solve --problem min-vertex-cover crates/campion-clique/tests/fixtures/two-triangles.dimacs
```

```text
status: Optimal
cost: 4
assignment: 1 2 4 5
```

The command reads DIMACS `p edge` and `p col` files and PACE `.gr` files by their `p`
line, compressed or not, and the assignment counts nodes from zero. Branch and bound is
the default. Use `--algorithm brute-force` for the exhaustive oracle on graphs of
at most 32 nodes. Earlier versions defaulted to brute force, so an invocation that relied
on that default now needs `--algorithm brute-force`.

`--time-limit SECONDS` stops the solve with the best cover so far, and
`--json` prints the run record instead.

## Rust

Depend on `campion-clique`, or on the facade, whose default `clique` feature includes it.

```rust
use campion_clique::vertex_cover::solve;
use campion_clique::{Instance, Problem};
use campion_core::{Limits, Outcome, SolutionChecker};
use campion_graph::Graph;

// A cycle 0 to 4.
let graph = Graph::from_edges(5, &[0, 1, 2, 3, 4], &[1, 2, 3, 4, 0])?;
let report = solve(&graph, Limits::default())?;

let Outcome::Optimal(cover) = report.outcome else { unreachable!() };
assert_eq!(cover.cost(), 3);
assert_eq!(Instance::new(&graph, Problem::MinVertexCover).check(&cover), Ok(()));
```

## Python

`campion.clique.min_vertex_cover` takes a `campion.graph.Graph` directly. This is the
instance of the Rust example:

```python
from campion import clique, graph

# A cycle 0 to 4.
cycle = graph.Graph(5, [0, 1, 2, 3, 4], [1, 2, 3, 4, 0])

result = clique.min_vertex_cover(cycle)
print(result.status, result.nodes)
```

```text
Status.Optimal [0 2 3]
```

The result, the limits and the errors are those of
[maximum independent set](clique-max-independent-set.md#python).

## C++

`campion::clique::min_vertex_cover` takes the `Graph` of `campion/graph` directly. This is
the instance of the Rust example:

```cpp
#include <campion/clique/Outcome.hpp>
#include <campion/clique/free_functions.hpp>
#include <campion/graph/Graph.hpp>

namespace clique = campion::clique;
namespace graph = campion::graph;

// A cycle 0 to 4.
const std::array<uint32_t, 5> sources{0, 1, 2, 3, 4};
const std::array<uint32_t, 5> targets{1, 2, 3, 4, 0};

auto cycle = graph::Graph::create(5, sources, targets).ok().value();
auto outcome = clique::min_vertex_cover(*cycle, std::nullopt, std::nullopt).ok().value();
// outcome->status() is Status::Optimal, and outcome->nodes() holds 0, 2 and 3.
```

The outcome, the limits and the errors are those of
[maximum independent set](clique-max-independent-set.md#c).

## Measured results

These figures come from `benchmarks/clique-min-vertex-cover.toml`, 9 PACE 2019 vertex
cover instances whose cover numbers are proven by HiGHS, with a 60-second time limit. They
were measured at commit `ceef8c15` on an Apple M1 Max with 10 logical cores and 64 GiB of
memory, running macOS, from one run of each instance while other work shared the machine.
To reproduce them, run this from a clean checkout. The output is evidence, so it is not
committed.

```sh
just bench benchmarks/clique-min-vertex-cover.toml > target/clique-min-vertex-cover.jsonl
```

| Instance | Nodes | Cover number | Status | Size found | Search nodes | Seconds |
|---|---:|---:|---|---:|---:|---:|
| `vc-exact_001` | 176 | 132 | Optimal | 132 | 0 | 0.0003 |
| `vc-exact_003` | 160 | 120 | Optimal | 120 | 0 | 0.0001 |
| `vc-exact_005` | 168 | 126 | Optimal | 126 | 0 | 0.0001 |
| `vc-exact_007` | 147 | 138 | Optimal | 138 | 0 | 0.0005 |
| `vc-exact_011` | 113 | 98 | Optimal | 98 | 0 | 0.0002 |
| `vc-exact_013` | 167 | 139 | Optimal | 139 | 0 | 0.0009 |
| `vc-exact_015` | 120 | 98 | Optimal | 98 | 0 | 0.0001 |
| `vc-exact_017` | 135 | 101 | Feasible | 101 | 6,639,517 | 60.0 |
| `vc-exact_019` | 149 | 113 | Feasible | 113 | 11,570,032 | 60.0 |

No line reports a contradiction. The first seven instances need no search node: the kernel
and the initial colouring bound of each component settle them. On `vc-exact_017` and `vc-exact_019` the time limit stopped the
search with a cover of the optimal size that it had not proved optimal, so the outcome is
`Feasible`.

The reference subset is `vc-exact_001`, `003`, `005`, `007`, `011`, `013` and `015`, on
each of which the solver finishes `Optimal`. The manifest leaves out instance 009, whose
optimum neither HiGHS nor the solver proved within a few minutes; the challenge manifest
holds it.

### Challenge instances

`benchmarks/clique-min-vertex-cover-challenge.toml` holds four PACE 2019 instances that the
solver does not finish, with the same 60-second limit: `vc-exact_017` and `vc-exact_019`
again, `vc-exact_009` without a known value, and `vc-exact_175`, which the solver refuses.
These figures were measured at commit `24261b43` on the same machine, from one run of each
instance while other work kept the machine heavily loaded, so a quieter machine would
search more nodes in the same time.

```sh
just bench benchmarks/clique-min-vertex-cover-challenge.toml > target/clique-min-vertex-cover-challenge.jsonl
```

| Instance | Nodes | Cover number | Status | Size found | Lower bound | Search nodes | Seconds |
|---|---:|---:|---|---:|---:|---:|---:|
| `vc-exact_009` | 200 | unknown | Feasible | 141 | 102 | 23,669,143 | 60.0 |
| `vc-exact_017` | 135 | 101 | Feasible | 101 | 87 | 41,020,987 | 60.0 |
| `vc-exact_019` | 149 | 113 | Feasible | 113 | 98 | 55,094,859 | 60.0 |
| `vc-exact_175` | 4000 | unknown | refused | none | none | none | none |

No line reports a contradiction. The lower bound is the one that [Limits](#limits)
describes, computed on the input after the search stops.

The kernel leaves `vc-exact_175` a component of 4000 nodes, above the solver's limit of
2048, so `vertex_cover::solve` returns `ComponentTooLarge` before any search. This is a
refusal by the solver, not a proof of infeasibility: every graph has a vertex cover.
`campion-bench` writes no line for a failed solve and stops there, so the manifest lists
175 last, and the command above writes three lines, reports the refusal on standard error
and exits with code 1.

All four come from PACE's first publication of the public set. PACE later renumbered the
set, and its later `vc-exact_175.gr` is a different graph of 3523 nodes. The solver refuses
that one too, with a component of 3521 nodes.

## The experimental branch and reduce solver

Maturity: experimental. The module is `campion_clique::branch_and_reduce`, and its id in run
records is `clique.branch_and_reduce`. `branch_and_reduce::solve` takes the same arguments
as `vertex_cover::solve` and also returns a minimum vertex cover. Only Rust and
`campion-bench` reach it. The command line and the bindings do not offer it, and it writes
no proofs.

`vertex_cover::solve` reduces the graph once and then searches the dense complement of each
component. This solver stays on the sparse graph. At every search node it applies the
kernel's rules again, splits the graph into components, and bounds each one. It then
branches on a node of largest degree: first it puts the node's neighbours in the cover, then
the node itself. It repeats the Nemhauser-Trotter rule only where the graph has lost a
quarter of its nodes since the rule last ran. It hands a component of at most 128 nodes and
at least 20% density to the maximum clique search on the complement.

The bound that decides the instances below is a greedy double clique cover: overlapping
maximal cliques that hold every node at least twice. An independent set has at most one node
in each clique, so it has at most half as many nodes as there are cliques. The solver skips
this bound on graphs of average degree above 40 and relies on a clique partition there. On
`vc-exact_175`, of average degree 286, the greedy cover took 4.7 seconds to prove that an
independent set has at most 260 nodes, and the partition 4 milliseconds to prove 100.

One budget of time and search nodes covers the solve, and `statistics.nodes` counts the
branches and the clique search's nodes. A stopped solve is `Feasible`. Its bound is computed
on the input graph after the search stops, with a `DoubleCliqueCover` as its witness: the
better of the bound of `vertex_cover::bound` and the greedy cover's. The solver takes graphs
whose kernel components have at most 4096 nodes, and returns its own `ComponentTooLarge`
otherwise.

### Results against the current solver

`benchmarks/clique-branch-and-reduce.toml` holds the 11 instances of the two manifests above
with the same 60-second limit. All three manifests were measured on 17 December 2026 at the
uncommitted change on `871863df`, one after the other, on an Apple M1 Max with 10 logical
cores and 64 GiB of memory, running macOS. Each instance ran once. Other work kept the
one-minute load between 53 and 121, so a quieter machine would search more nodes in the same
time.

```sh
just bench benchmarks/clique-branch-and-reduce.toml > target/clique-branch-and-reduce.jsonl
```

| Instance | Solver | Status | Size found | Lower bound | Search nodes | Seconds |
|---|---|---|---:|---:|---:|---:|
| `vc-exact_001` | `branch_and_reduce` | Optimal | 132 | 132 | 0 | < 0.001 |
| | `min_vertex_cover` | Optimal | 132 | 132 | 0 | < 0.001 |
| `vc-exact_003` | `branch_and_reduce` | Optimal | 120 | 120 | 0 | < 0.001 |
| | `min_vertex_cover` | Optimal | 120 | 120 | 0 | < 0.001 |
| `vc-exact_005` | `branch_and_reduce` | Optimal | 126 | 126 | 0 | < 0.001 |
| | `min_vertex_cover` | Optimal | 126 | 126 | 0 | < 0.001 |
| `vc-exact_007` | `branch_and_reduce` | Optimal | 138 | 138 | 0 | < 0.001 |
| | `min_vertex_cover` | Optimal | 138 | 138 | 0 | < 0.001 |
| `vc-exact_011` | `branch_and_reduce` | Optimal | 98 | 98 | 0 | < 0.001 |
| | `min_vertex_cover` | Optimal | 98 | 98 | 0 | < 0.001 |
| `vc-exact_013` | `branch_and_reduce` | Optimal | 139 | 139 | 0 | < 0.001 |
| | `min_vertex_cover` | Optimal | 139 | 139 | 0 | < 0.001 |
| `vc-exact_015` | `branch_and_reduce` | Optimal | 98 | 98 | 0 | < 0.001 |
| | `min_vertex_cover` | Optimal | 98 | 98 | 0 | < 0.001 |
| `vc-exact_017` | `branch_and_reduce` | Optimal | 101 | 101 | 133 | 0.016 |
| | `min_vertex_cover` | Feasible | 101 | 87 | 38,072,819 | 60.0 |
| `vc-exact_019` | `branch_and_reduce` | Optimal | 113 | 113 | 475 | 0.060 |
| | `min_vertex_cover` | Feasible | 113 | 98 | 49,262,299 | 60.0 |
| `vc-exact_009` | `branch_and_reduce` | Feasible | 138 | 117 | 178,502 | 60.0 |
| | `min_vertex_cover` | Feasible | 141 | 102 | 21,727,233 | 60.0 |
| `vc-exact_175` | `branch_and_reduce` | Feasible | 3924 | 3900 | 144,613 | 60.1 |
| | `min_vertex_cover` | refused | none | none | none | none |

The figures of `min_vertex_cover` for 017 and 019 are from the challenge manifest. Its other
manifest gave the same sizes and bounds, with 40,718,524 and 51,829,061 search nodes. No line
reports a contradiction.

- **`vc-exact_017` and `vc-exact_019`** are proved optimal, with covers of 101 and 113 nodes,
  in under 0.1 seconds each.
- **`vc-exact_175`** is accepted and searched, but not solved: the time limit stopped the
  solver with a cover of 3924 nodes and a lower bound of 3900. A separate run of this
  instance alone under `/usr/bin/time -l` peaked at 378 MB of resident memory and ended with a
  cover of 3923 nodes.
- **`vc-exact_009`** stays open, with a smaller cover and a higher lower bound than the
  current solver's.

## References

- G. L. Nemhauser and L. E. Trotter, Vertex packings: structural properties and
  algorithms, Mathematical Programming 8, 1975.
- T. Akiba and Y. Iwata, Branch-and-reduce exponential/FPT algorithms in practice: a case
  study of vertex cover, Theoretical Computer Science 609, 2016,
  <https://arxiv.org/abs/1411.2680>.
- D. Hespe, S. Lamm, C. Schulz and D. Strash, WeGotYouCovered: the winning solver from the
  PACE 2019 challenge, vertex cover track, <https://arxiv.org/abs/1908.06795>: a portfolio of
  branch and reduce and maximum clique search on the complement.
- PACE 2019 vertex cover track, <https://pacechallenge.org/2019/vc/vc_exact/>, instances
  under CC BY 4.0, <https://doi.org/10.5281/zenodo.3354609>.
