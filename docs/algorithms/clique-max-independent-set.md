# Maximum independent set

Maturity: preview. The module is `campion_clique::independent_set`, reached through the
facade as `campion::clique::independent_set`, and its id in run records is
`clique.max_independent_set`. Python reaches it as `campion.clique.max_independent_set`,
and C++ as `campion::clique::max_independent_set`.

## What it does

`independent_set::solve` takes a `campion_graph::Graph` and `campion_core::Limits` and
returns a `Report` whose solution is a maximum independent set: its nodes in ascending
order, with their number as the cost, which the solver maximises. Self-loops and parallel
edges are inert. A finished solve is `Optimal`.

## The algorithm

1. `kernel::reduce` reduces the graph, after Akiba and Iwata. The degree rule takes nodes
   of degree 0, nodes of degree 1 and nodes of degree 2 whose neighbours are adjacent.
   Folding replaces a node of degree 2 whose neighbours are not adjacent, and its two
   neighbours, by one merged node. The domination rule removes a node u whose neighbour v
   has no neighbour outside u and the neighbours of u. The twin rule takes or folds two
   nodes of degree 3 with the same neighbours. The Nemhauser-Trotter kernel solves the
   linear relaxation of vertex cover through a maximum matching of the bipartite double
   cover, and settles the nodes of value 0 and 1. The local rules run until none applies,
   then the kernel, until a round of the kernel settles nothing.
2. The reduced graph splits into connected components. An independent set of a graph is
   a clique of its complement, so the [maximum clique solver](clique-max-clique.md) finds
   each component's set on the component's complement.
3. The solution is the lift of the components' cliques: the reductions' steps, replayed
   backwards, turn an independent set of the reduced graph into one of the input, larger
   by the number of nodes the reductions settled.

The complement of a sparse component is dense, so each component may have at most
`independent_set::MAX_COMPONENT_NODES`, 2048, nodes. A larger one is the error
`ComponentTooLarge`, returned before any complement is built, so it never depends on the
limits. The rustdocs of `independent_set` and `kernel` give the rules and their proofs.

## Limits

`Limits` cover the whole solve: the kernel and every component's search share one budget of
time and search nodes. The kernel always runs to completion and visits no search node.
Before each component the solver stops if the budget is spent, and otherwise searches the
component with what is left. `statistics.nodes` counts the search nodes of all components.

A stopped solve keeps what it has: a stopped component contributes the best clique of its
search, and a component not yet searched contributes no nodes. The lift turns any
independent set of the reduced graph into one of the input, so a stopped solve is
`Feasible`, never `Unknown`. The solve is deterministic, so a node limit stops it at the
same point on every run, and a graph that the kernel decides completely is optimal under
any limit.

A stopped solve's bound is an upper bound on the size of an independent set of the input.
Its witness is a `campion_clique::clique_cover::DoubleCliqueCover`, cliques of the input
that hold every node at least twice: an independent set meets each clique at most once,
so it has at most half as many nodes as the cliques, summed over the groups of nodes that
cliques sharing nodes join. In each connected component the solver takes the tighter of
two covers: the edges and nodes of a maximum matching of the bipartite double cover, which
prove the Nemhauser-Trotter bound of the linear relaxation, and a greedy clique partition
with each clique listed twice. It computes the bound after the search stops, with one
maximum matching, so a stopped solve can run that long past a time limit. The kernel's
reductions can prove tighter bounds, but on the reduced graph, which a reader of the input
cannot check.

## The bound without a search

`independent_set::bound` takes a `Graph` and returns the same upper bound and
`DoubleCliqueCover` without the kernel or a search, as a `campion_core::Bound`. It suits a
caller that prunes an outer search by the largest independent set a graph could hold, or
screens instances before solving them. Its cost is dominated by one Hopcroft-Karp maximum
matching of the bipartite double cover; the greedy clique partition and the rest take
O(n + m log n), so it runs in O(n + m√n) time for n nodes and m edges. It takes graphs of
any size, since it builds no complement. It bounds the independence number from
above.

## Proof logging

This solver writes no proofs. `campion_clique::proof::solve` returns
`ProofError::Unsupported` for `Problem::MaxIndependentSet`, and the command line refuses
`--proof` for it. For a proof, solve maximum clique on the complement with the
[maximum clique solver](clique-max-clique.md#proof-logging); the kernel's reductions are
not logged.

## Checking a result

`campion_clique::Instance` implements `campion_core::SolutionChecker`. For
`Problem::MaxIndependentSet` the checker confirms from the graph alone that the nodes are
distinct, in range and pairwise non-adjacent, and recomputes the cost as their number. It
shares no code with the solver. `DoubleCliqueCover::check` confirms the witness of a
stopped solve from the graph alone and returns the bound it proves.

## The oracle

`campion_clique::brute_force`, the registry entry `clique.brute_force`, tries every set of
nodes of graphs of at most 32 nodes. Tests compare this solver and the vertex cover solver
with it on G(n, p) graphs of 1 to 16 nodes at edge densities from 0 to 100%, check that
each reduction keeps the optimum of generated graphs, check how limits stop the solve, and
check, as a property test, that renaming the nodes keeps the optimum.

## Command line

```sh
cargo run --release -p campion-cli -- clique solve --problem max-independent-set crates/campion-clique/tests/fixtures/two-triangles.dimacs
```

```text
status: Optimal
cost: 2
assignment: 0 3
```

The command reads DIMACS `p edge` and `p col` files and PACE `.gr` files by their `p`
line, compressed or not, and the assignment counts nodes from zero. Branch and bound is
the default. Use `--algorithm brute-force` for the exhaustive oracle on graphs of
at most 32 nodes. Earlier versions defaulted to brute force, so an invocation that relied
on that default now needs `--algorithm brute-force`.

`--time-limit SECONDS` stops the solve with the best set so far, and
`--json` prints the run record instead.

## Rust

Depend on `campion-clique`, or on the facade, whose default `clique` feature includes it.

```rust
use campion_clique::independent_set::solve;
use campion_clique::{Instance, Problem};
use campion_core::{Limits, Outcome, SolutionChecker};
use campion_graph::Graph;

// A cycle 0 to 4.
let graph = Graph::from_edges(5, &[0, 1, 2, 3, 4], &[1, 2, 3, 4, 0])?;
let report = solve(&graph, Limits::default())?;

let Outcome::Optimal(set) = report.outcome else { unreachable!() };
assert_eq!(set.cost(), 2);
assert_eq!(Instance::new(&graph, Problem::MaxIndependentSet).check(&set), Ok(()));
```

## Python

`campion.clique.max_independent_set` takes a `campion.graph.Graph` directly. This is the
instance of the Rust example:

```python
from campion import clique, graph

# A cycle 0 to 4.
cycle = graph.Graph(5, [0, 1, 2, 3, 4], [1, 2, 3, 4, 0])

result = clique.max_independent_set(cycle)
print(result.status, result.nodes)
```

```text
Status.Optimal [1 4]
```

The result, the keyword arguments `time_limit` and `node_limit` and their errors are those
of [maximum clique](clique-max-clique.md#python), with the [Limits](#limits) above. A
component too large for the search raises `ValueError`.

## C++

`campion::clique::max_independent_set` takes the `Graph` of `campion/graph` directly. This
is the instance of the Rust example:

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
auto outcome = clique::max_independent_set(*cycle, std::nullopt, std::nullopt).ok().value();
// outcome->status() is Status::Optimal, and outcome->nodes() holds 1 and 4.
```

The outcome, the time and node limits and their errors are those of
[maximum clique](clique-max-clique.md#c), with the [Limits](#limits) above. A component too
large for the search gives `SolveError::ComponentTooLarge`.

## Measured results

These figures come from `benchmarks/clique-max-independent-set.toml`, 9 PACE 2019 vertex
cover instances whose independence numbers follow from cover numbers proven by HiGHS, with
a 60-second time limit. They were measured at commit `ceef8c15` on an Apple M1 Max with 10
logical cores and 64 GiB of memory, running macOS, from one run of each instance while
other work shared the machine. To reproduce them, run this from a clean checkout. The
output is evidence, so it is not committed.

```sh
just bench benchmarks/clique-max-independent-set.toml > target/clique-max-independent-set.jsonl
```

| Instance | Nodes | Independence number | Status | Size found | Search nodes | Seconds |
|---|---:|---:|---|---:|---:|---:|
| `vc-exact_001` | 176 | 44 | Optimal | 44 | 0 | 0.0003 |
| `vc-exact_003` | 160 | 40 | Optimal | 40 | 0 | 0.0001 |
| `vc-exact_005` | 168 | 42 | Optimal | 42 | 0 | 0.0001 |
| `vc-exact_007` | 147 | 9 | Optimal | 9 | 0 | 0.0002 |
| `vc-exact_011` | 113 | 15 | Optimal | 15 | 0 | 0.0001 |
| `vc-exact_013` | 167 | 28 | Optimal | 28 | 0 | 0.0005 |
| `vc-exact_015` | 120 | 22 | Optimal | 22 | 0 | 0.0001 |
| `vc-exact_017` | 135 | 34 | Feasible | 34 | 5,946,399 | 60.0 |
| `vc-exact_019` | 149 | 36 | Feasible | 36 | 9,026,238 | 60.0 |

No line reports a contradiction. The first seven instances need no search node: the kernel
and the initial colouring bound of each component settle them. On `vc-exact_017` and `vc-exact_019` the time limit stopped the
search with a set of the optimal size that it had not proved optimal, so the outcome is
`Feasible`.

The reference subset is `vc-exact_001`, `003`, `005`, `007`, `011`, `013` and `015`, on
each of which the solver finishes `Optimal`. The manifest leaves out instance 009, whose
optimum neither HiGHS nor the solver proved within a few minutes.

The [vertex cover challenge manifest](clique-min-vertex-cover.md#challenge-instances) runs
`vc-exact_009`, `017`, `019` and `175` through this solver, since a vertex cover solve
returns the nodes outside its independent set. The independent set it finds has the
graph's number of nodes less the cover's size. The solver refuses `vc-exact_175` for either
problem with `ComponentTooLarge`, because its kernel leaves a component of 4000 nodes.

## References

- G. L. Nemhauser and L. E. Trotter, Vertex packings: structural properties and
  algorithms, Mathematical Programming 8, 1975.
- T. Akiba and Y. Iwata, Branch-and-reduce exponential/FPT algorithms in practice: a case
  study of vertex cover, Theoretical Computer Science 609, 2016.
- PACE 2019 vertex cover track, <https://pacechallenge.org/2019/vc/vc_exact/>, instances
  under CC BY 4.0, <https://doi.org/10.5281/zenodo.3354609>.
