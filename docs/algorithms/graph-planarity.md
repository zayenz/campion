# Planarity

Maturity: preview. The module is `campion_graph::planarity`, reached through the
facade as `campion::graph::planarity`, and its id in run records is `graph.planarity`.
Python reaches it as `campion.graph.planarity`, and C++ as `campion::graph::planarity`.

## What it does

A graph is planar if it can be drawn in the plane so that no two edges cross. Circuit
layouts, road maps and the outlines of solid shapes give such graphs, and some hard problems
become easy on them. `planarity::solve` takes a `Graph` and returns a `PlanarityOutcome`
that proves its verdict:

- `Planar(embedding)`: an `Embedding`, a drawing without crossings. Its `rotation` gives the
  order of the edges round each node, and its `face_count` the number of regions into which
  the drawing divides the plane.
- `NonPlanar(subdivision)`: a `KuratowskiSubdivision`, a part of the graph that cannot be
  drawn. Its `graph` is `K5`, five nodes joined to each other, or `K33`, three nodes each
  joined to three others, and its `edges` form that graph with each edge replaced by a path.
  By Kuratowski's theorem every non-planar graph holds one.

`planarity::is_planar` returns the verdict alone.

The rotation holds every arc once: those that leave node 0 in clockwise order, then those
that leave node 1, and so on. Arc `2e` runs along edge `e` from its first end to its second,
and arc `2e + 1` back. To walk round a face, keeping it on the left, follow an arc to its
head and leave by the arc clockwise after its reverse there. The rotation holds no
coordinates.

Self-loops and parallel edges do not change the verdict, but the rotation includes them.
Parallel edges lie side by side, and a self-loop's two arcs are adjacent. Each self-loop, and
each parallel edge after the first, adds one face. The components of a graph that is not
connected share the outer face, so a planar graph of n nodes, m edges and c components has
m - n + c + 1 faces.

The algorithm is the left-right test of de Fraysseix and Rosenstiehl, as Brandes states it.
A depth-first search orients the edges, a second walk checks that the edges outside the tree
fit on its two sides without a conflict, and a third places them. This takes
O(n log n + m) time. No step recurses, so a long path cannot overflow the call stack.

The test does not itself produce a subdivision. `solve` finds one by deleting groups of
edges for as long as the rest stays non-planar, with a new test after each deletion. On a
non-planar graph this takes O(n² log n + m) time in the worst case, so call `is_planar` when
only the verdict matters. The subdivision has no spare edges, but the graph may hold a
smaller one elsewhere.

Permuting the edges changes neither the verdict nor the order of each node's neighbours in
the rotation, nor the pairs of nodes that the subdivision joins. The solver runs to
completion, so a time limit does not stop it and the runner refuses a node limit.

## Checking a result

`planarity::Instance` checks either result against the graph alone. `check_embedding`
confirms that the rotation holds each arc once, at the node it leaves. It then walks round
every face and confirms Euler's formula, nodes - edges + faces = 2, for each component with
an edge, which only a drawing without crossings meets. It also confirms the face count.
`check_subdivision` confirms that the edges are distinct, that the branch nodes have the
number and degree of those of K5 or K3,3, and that the paths between them join them as that
graph's edges do. Both share nothing with the search. They reject a claim with
`planarity::Violation`, which names the arc, edge or node at fault.

## The oracle

`campion_graph::brute_force::is_planar` uses Wagner's theorem: a graph is planar exactly when
no contraction and deletion of its edges leaves K5 or K3,3. It searches the contractions.
Above `MAX_MINOR_NODES`, which is 10 nodes, it returns `TooManyMinorNodes` without searching.
Tests compare the solver with it on small random graphs, both planar and not.

## Command line

```sh
cargo run --release -p campion-cli -- graph planarity crates/campion-graph/tests/fixtures/tiny-edge.dimacs
```

```text
status: Feasible
summary: 4
assignment: 0 3 8 2 1 7 4 5 9 6
```

`campion graph planarity` reads a DIMACS `p edge` file, which may be compressed as `.gz`,
`.xz` or `.zst`, and ignores its weights: an edge of infinite weight is an edge like any
other. The `summary` line is the number of faces, as a summary, because the problem has no
objective. The `assignment` line is the rotation. Edges, and so arcs, count from zero in the
order of the file. `statistics.nodes` is zero, because it does not search.

A graph that is not planar prints `status: Infeasible` and exits with code 3.

```sh
cargo run --release -p campion-cli -- graph planarity crates/campion-graph/tests/fixtures/kuratowski-edge.dimacs
```

```text
status: Infeasible
evidence: kuratowski_subdivision
```

`--json` prints the run record instead, whose `evidence` holds the subdivision:

```json
{"kind":"kuratowski_subdivision","payload":{"edges":[0,1,2,3,4,5,6,7,8,9],"graph":"K3,3"}}
```

`graph` is `K5` or `K3,3`, and `edges` lists its edges in ascending order. `--help` lists the
exit codes. A file that cannot be read, or of another DIMACS form, prints an error and exits
with code 1.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`graph` feature.

```rust
use campion_graph::Graph;
use campion_graph::planarity::{Instance, KuratowskiGraph, PlanarityOutcome, solve};

// A square with both its diagonals: one of them can go round the outside.
let graph = Graph::from_edges(4, &[0, 1, 2, 3, 0, 1], &[1, 2, 3, 0, 2, 3])?;
let PlanarityOutcome::Planar(embedding) = solve(&graph) else {
    panic!("four nodes are always planar");
};
assert_eq!(embedding.face_count, 4);
assert_eq!(Instance::new(&graph).check_embedding(&embedding), Ok(()));

// Three houses, 0 to 2, each joined to three utilities, 3 to 5.
let graph = Graph::from_edges(6, &[0, 0, 0, 1, 1, 1, 2, 2, 2], &[3, 4, 5, 3, 4, 5, 3, 4, 5])?;
let PlanarityOutcome::NonPlanar(witness) = solve(&graph) else {
    panic!("K3,3 is not planar");
};
assert_eq!(witness.graph, KuratowskiGraph::K33);
assert_eq!(Instance::new(&graph).check_subdivision(&witness), Ok(()));
```

## Python

`campion.graph.planarity` returns the outcome of `solve`, and `campion.graph.is_planar` the
verdict alone. These are the instances of the Rust example:

```python
from campion import graph

# A square with both its diagonals: one of them can go round the outside.
square = graph.Graph(4, [0, 1, 2, 3, 0, 1], [1, 2, 3, 0, 2, 3])
embedding = graph.planarity(square)
print(type(embedding).__name__, embedding.face_count, embedding.rotation)

# Three houses, 0 to 2, each joined to three utilities, 3 to 5.
houses = graph.Graph(6, [0, 0, 0, 1, 1, 1, 2, 2, 2], [3, 4, 5, 3, 4, 5, 3, 4, 5])
subdivision = graph.planarity(houses)
print(type(subdivision).__name__, subdivision.graph, subdivision.edges)
print(graph.is_planar(houses))
```

```text
Embedding 4 [ 0  7  8  1  2 10  9  4  3  6 11  5]
KuratowskiSubdivision K3,3 [0 1 2 3 4 5 6 7 8]
False
```

On a planar graph it returns an `Embedding`, whose `rotation` is a read-only `int64` array of
arcs, and otherwise a `KuratowskiSubdivision`, whose `graph` is `"K5"` or `"K3,3"` and whose
`edges` are a read-only `int64` array of the input's edge ids in ascending order. Use
`isinstance` to tell them apart. The results match Rust's exactly. Python has no checker, so
to check a result, use the Rust one. A `Digraph` raises `TypeError`. The solve releases the
GIL and runs to completion, so Ctrl-C has no effect until it returns.

## C++

`campion::graph::planarity` takes a `Graph` and returns a `PlanarityOutcome`. These are
the instances of the Rust example:

```cpp
#include <campion/graph/Embedding.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/graph/KuratowskiSubdivision.hpp>
#include <campion/graph/PlanarityOutcome.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

// A square with both its diagonals: one of them can go round the outside.
const std::array<uint32_t, 6> square_sources{0, 1, 2, 3, 0, 1};
const std::array<uint32_t, 6> square_targets{1, 2, 3, 0, 2, 3};
auto square = graph::Graph::create(4, square_sources, square_targets).ok().value();
auto drawn = graph::planarity(*square).ok().value();
// drawn->embedding()->face_count() is 4, and drawn->subdivision() is null.

// Three houses, 0 to 2, each joined to three utilities, 3 to 5.
const std::array<uint32_t, 9> house_ends{0, 0, 0, 1, 1, 1, 2, 2, 2};
const std::array<uint32_t, 9> utility_ends{3, 4, 5, 3, 4, 5, 3, 4, 5};
auto houses = graph::Graph::create(6, house_ends, utility_ends).ok().value();
auto refuted = graph::planarity(*houses).ok().value();
// refuted->subdivision()->graph() is KuratowskiGraph::K33, and refuted->embedding() is null.
```

`is_planar()` on the outcome gives the verdict. `embedding()` returns a null pointer if the
graph is not planar, and `subdivision()` returns one if it is, so exactly one of them is set.
Both pointers, and the spans read through them, live as long as the outcome. `rotation()` and
`edges()` hold `uint32_t` arc and edge ids of the input graph, equal to those Rust returns.
`campion::graph::is_planar` returns the verdict alone and does not extract a subdivision.
C++ has no checker, so to check a result, use the Rust one.

Only an undirected `Graph` is accepted. Both functions return an error result only as
`PlanarityError::Panic`, when Campion panicked, which is a bug. `Graph::create` refuses its
input with the `GraphError` values that [Kruskal's page](graph-kruskal.md#c) lists. The solve
runs to completion.

## Benchmarks

`benchmarks/graph-planarity.toml` holds three planar graphs: random triangulations of 10 and
20,000 nodes from `campion_graph::generators::planar_triangulation`, and a series-parallel
graph of 2,000 nodes. All are connected, so Euler's formula gives each face count. The oracle
confirms the smallest, and the manifest test checks every embedding. A graph that is not
planar records infeasible, which the benchmark's regression value treats as a change, so
there is none.

`just crosscheck` compares the verdict on each instance with NetworkX's `check_planarity`,
and has NetworkX check the rotation.

The figures below come from that manifest, which has a 60-second time limit. They were
measured at commit `7b122014`, with rustc 1.98.1, on an Apple M1 Max with 10 logical cores
and 64 GiB of memory, running macOS. They were measured under load: other work kept the load
average between 140 and 146, so an idle machine may give shorter and less scattered
times. Each time is that of the solve alone, as the median and the range of three runs. To
reproduce them, run this from a clean checkout. The output is evidence, so it is not
committed.

```sh
just bench benchmarks/graph-planarity.toml > target/graph-planarity.jsonl
```

| Instance | Nodes | Edges | Faces | Median microseconds | Range |
|---|---:|---:|---:|---:|---:|
| `triangulation-10-1.dimacs` | 10 | 24 | 16 | 149 | 137 to 155 |
| `series-parallel-2000-1.dimacs` | 2,000 | 2,987 | 989 | 783 | 779 to 790 |
| `triangulation-20000-1.dimacs` | 20,000 | 59,994 | 39,996 | 43,467 | 26,609 to 73,113 |

All nine runs found the graph planar with the recorded number of faces, and none reported a
contradiction or a changed regression value. No instance times the search for a Kuratowski
subdivision, because the manifest holds planar graphs only.

## References

- U. Brandes, The left-right planarity test, manuscript, 2009.
- H. de Fraysseix, P. Ossona de Mendez and P. Rosenstiehl, Trémaux trees and planarity,
  International Journal of Foundations of Computer Science 17(5), 2006.
- K. Kuratowski, Sur le problème des courbes gauches en topologie, Fundamenta Mathematicae
  15, 1930.
- K. Wagner, Über eine Eigenschaft der ebenen Komplexe, Mathematische Annalen 114, 1937.
