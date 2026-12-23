# Maximal cliques

Maturity: preview. The function is `campion_graph::maximal_cliques::enumerate`,
reached through the facade as `campion::graph::maximal_cliques::enumerate`, and its id in
run records is `graph.maximal_cliques`. Python reaches it as `campion.graph.maximal_cliques`
and C++ as `campion::graph::maximal_cliques`.

## What it does

A clique is a set of nodes, each adjacent to all the others, and it is maximal when no
other node is adjacent to all of its nodes. `maximal_cliques::enumerate` takes a `Graph`
and a callback, and calls the callback once for each maximal clique, with the clique's
nodes in ascending order. The callback returns `ControlFlow::Continue(())` to go on or
`ControlFlow::Break(())` to stop, and a stop ends the enumeration at once, without
another call. `enumerate` returns `Break` if the callback stopped it and `Continue` once
every maximal clique has been visited.

The enumeration never holds the list of cliques, so its memory does not grow with their
number, which can be exponential in the number of nodes. A caller that needs the list
collects it in the callback. The order in which the cliques arrive is not part of the
contract.

## Graph semantics

Cliques are those of the simple graph underneath the input, as `SimpleGraph` gives it,
so self-loops and parallel edges change nothing, and neither does the order of the input
edges. An isolated node is a maximal clique of its own. A graph with no nodes has no
maximal clique, as in NetworkX's `find_cliques`.

## The algorithm

Bron and Kerbosch's backtracking search grows a clique `R` with candidates `P`, the
nodes adjacent to all of `R` that may still join it, and excluded nodes `X`, those
adjacent to all of `R` whose cliques with `R` were already reported. `R` is maximal when
`P` and `X` are both empty. Tomita, Tanaka and Takahashi's pivot is a node of `P ∪ X`
with the most neighbours in `P`, and only the candidates that are not its neighbours open
a branch, because every maximal clique that extends `R` holds the pivot or one of its
non-neighbours.

Eppstein, Löffler and Strash start the search once from each node `v` of a degeneracy
order, with `R = {v}`, `P` its later neighbours and `X` its earlier ones. Each maximal
clique is then found from its earliest node only, and exactly once, and every set the
search holds lies within the neighbours of one node. The order comes from
[`degeneracy::core_decomposition`](graph-degeneracy.md).

With degeneracy `d` and n nodes, the search takes O(d·n·3^(d/3)) time, up to a
logarithmic factor for the adjacency tests, which search sorted neighbour lists. Such
a graph has at most (n − d)·3^(d/3) maximal cliques, so this is near the time to list
them. Its
memory is O(n + m) for the graph and O(d·Δ) for the search, Δ the largest degree,
however many cliques there are. The recursion is no deeper than the largest clique.

## The oracle

`campion_graph::brute_force::maximal_cliques` lists the maximal cliques of a graph of at
most 16 nodes by trying every set of nodes. The tests compare the two on generated
multigraphs, check the definition and that no clique repeats on larger ones, show that
permuting the input edges keeps the same cliques, and stop the enumeration at chosen
points.

## Command line

```sh
cargo run --release -p campion-cli -- graph maximal-cliques crates/campion-graph/tests/fixtures/tiny-edge.dimacs
```

```text
status: Feasible
summary: 2
assignment: 0 1 0 1
```

`campion graph maximal-cliques` reads a DIMACS `p edge` file, a whitespace edge list, a
Matrix Market coordinate file or a METIS graph, which may be compressed as `.gz`, `.xz`
or `.zst`, and ignores each edge's weight, with the layouts of
[`campion graph triangles`](graph-triangles.md#command-line). The `summary` line is the
number of maximal cliques, a summary, because the problem has no objective. The
`assignment` line gives the number of maximal cliques of each size, from size zero. Here
nodes 0, 1 and 3 form a triangle through a parallel edge, and node 2 has only a
self-loop, so there is one clique of one node and one of three.

The command counts the cliques as they arrive and keeps none of them, so its memory stays
that of the graph. `--json` prints the run record instead of the summary, and `--help`
lists the exit codes. An instance that cannot be read prints an error and exits with code
1, and so does a count too large for a finite 64-bit cost. The cost is a summary, so the
status is always feasible, never optimal or infeasible, and the record has no bound.
`statistics.nodes` is zero.

## Rust

The crate is not published yet, so depend on it by path, or on the facade.

```rust
use std::ops::ControlFlow;

use campion_graph::{Graph, NodeId, maximal_cliques};

// A triangle 0, 1, 2 with a pendant node 3 on node 0, and an isolated node 4.
let graph = Graph::from_edges(5, &[0, 1, 2, 0], &[1, 2, 0, 3])?;

let mut cliques = Vec::new();
let flow = maximal_cliques::enumerate(&graph, |clique| {
    cliques.push(clique.to_vec());
    ControlFlow::Continue(())
});
cliques.sort();
assert_eq!(flow, ControlFlow::Continue(()));
assert_eq!(cliques.len(), 3);
assert_eq!(cliques[0], [NodeId::new(0), NodeId::new(1), NodeId::new(2)]);

// Find a clique of at least three nodes, and stop there.
let mut found = None;
let flow = maximal_cliques::enumerate(&graph, |clique| {
    if clique.len() < 3 {
        return ControlFlow::Continue(());
    }
    found = Some(clique.to_vec());
    ControlFlow::Break(())
});
assert_eq!(flow, ControlFlow::Break(()));
assert_eq!(found.map(|clique| clique.len()), Some(3));
```

## Python

`campion.graph` builds a `Graph` from a node count and two arrays of edge ends, and
`maximal_cliques` returns the cliques as a list. This is the instance of the Rust
example:

```python
from campion import graph

# A triangle 0, 1, 2 with a pendant node 3 on node 0, and an isolated node 4.
triangle = graph.Graph(5, [0, 1, 2, 0], [1, 2, 0, 3])

cliques = sorted(clique.tolist() for clique in graph.maximal_cliques(triangle))
print(cliques)
print(len(graph.maximal_cliques(triangle, limit=1)))
```

```text
[[0, 1, 2], [0, 3], [4]]
1
```

Each clique is a read-only `int64` array of its nodes in ascending order, and the list
holds the cliques in the order the Rust callback receives them, so the cliques match
Rust's exactly. With `limit`, the enumeration stops once it has that many cliques, through
the Rust callback, so no Python code runs during the enumeration. Unlike the Rust
callback, the list holds every clique it returns, so without a limit its memory grows with
the number of cliques. A negative `limit` raises `ValueError` and a `Digraph` raises
`TypeError`. The enumeration releases the GIL and runs until it finishes or reaches the
limit, so Ctrl-C has no effect until it returns.

## C++

`campion::graph::maximal_cliques` takes a `Graph` and an optional limit, and returns the
cliques in one `MaximalCliques`. This is the instance of the Rust example:

```cpp
#include <campion/graph/Graph.hpp>
#include <campion/graph/MaximalCliques.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

// A triangle 0, 1, 2 with a pendant node 3 on node 0, and an isolated node 4.
const std::array<uint32_t, 4> sources{0, 1, 2, 0};
const std::array<uint32_t, 4> targets{1, 2, 0, 3};

auto triangle = graph::Graph::create(5, sources, targets).ok().value();
auto found = graph::maximal_cliques(*triangle, std::nullopt).ok().value();
// found->count() is 3, and the cliques are 0, 1, 2 and 0, 3 and 4, in the order
// the enumeration finds them.
auto first = graph::maximal_cliques(*triangle, 1).ok().value();
// first->count() is 1.
```

Clique `i` is the entries of `nodes()` from `offsets()[i]` up to, but not including,
`offsets()[i + 1]`, in ascending order. `offsets()` holds `count() + 1` values, starting
with 0. The nodes are `uint32_t` and the offsets and the count `size_t`, and every span
lives as long as the result. The cliques come in the order the Rust callback receives
them, so they match Rust's exactly. With a limit, the enumeration stops once it has that
many cliques, through the Rust callback, so no C++ code runs during the enumeration.
Unlike the Rust callback, the result holds every clique it returns, so without a limit
its memory grows with the number of cliques. Only an undirected `Graph` is accepted. The
call returns an error result only as `CliqueError::Panic`, when Campion panicked, which
is a bug. `Graph::create` refuses its input with the `GraphError` values that
[Kruskal's page](graph-kruskal.md#c) lists. The enumeration runs until it finishes or
reaches the limit.

## Measured results

`benchmarks/graph-maximal-cliques.toml` holds five generated graphs: a dense random
graph of 16 nodes, a random graph of 200 nodes that joins 8,000 of its pairs and has
87,419 maximal cliques of up to nine nodes, a sparser one of 1,000 nodes, a ring of 800
cliques of five nodes and a sparse random graph of 50,000 nodes. The first count comes
from the oracle, and the others are regression values, the solver's own results. The
manifest's test compares the first entry's counts by size with the oracle's, and `just
crosscheck` compares every entry's counts by size with NetworkX's `find_cliques`.

The figures below come from that manifest, which has a 60-second time limit. They were
measured at commit `f39b05c4` on an Apple M1 Max with 10 logical cores and 64 GiB of
memory, running macOS, while other work kept the load average at about 270. The time is
that of the solve alone, from one run of each instance. To reproduce them, run this from a
clean checkout. The output is evidence, so it is not committed.

```sh
just bench benchmarks/graph-maximal-cliques.toml > target/graph-maximal-cliques.jsonl
```

| Instance | Nodes | Edges | Maximal cliques | Microseconds |
|---|---:|---:|---:|---:|
| `gnm-16-1.dimacs` | 16 | 64 | 28 | 89.666 |
| `gnm-200-1.dimacs` | 200 | 8,000 | 87,419 | 120,202.750 |
| `gnm-1000-1.dimacs` | 1,000 | 8,000 | 6,874 | 2,284.333 |
| `ring-of-cliques-800x5-1.dimacs` | 4,000 | 9,600 | 2,143 | 1,371.458 |
| `gnm-50000-1.dimacs` | 50,000 | 400,000 | 398,667 | 134,069.209 |

All five runs finished with an optimal outcome, the count matching the recorded one, and no
contradiction.

## References

- C. Bron and J. Kerbosch, Algorithm 457: finding all cliques of an undirected graph,
  Communications of the ACM 16(9), 1973.
- E. Tomita, A. Tanaka and H. Takahashi, The worst-case time complexity for generating
  all maximal cliques and computational experiments, Theoretical Computer Science 363(1),
  2006.
- D. Eppstein, M. Löffler and D. Strash, Listing all maximal cliques in sparse graphs in
  near-optimal time, ISAAC 2010, [arXiv:1006.5440](https://arxiv.org/abs/1006.5440).
- D. Eppstein and D. Strash, Listing all maximal cliques in large sparse real-world
  graphs, SEA 2011, [arXiv:1103.0318](https://arxiv.org/abs/1103.0318).
