# Core decomposition and degeneracy

Maturity: preview. The module is `campion_graph::degeneracy`, reached through the facade as
`campion::graph::degeneracy`, and its id in run records is `graph.degeneracy`.
Python reaches it as `campion.graph.core_decomposition`, and C++ as
`campion::graph::core_decomposition`.

## What it does

The k-core of a graph is its largest subgraph in which every node has at least k
neighbours. A node's core number is the largest k whose k-core holds it, and the graph's
degeneracy is the largest core number. A degeneracy order lists the nodes so that each
has at most that many neighbours after it, and no order does better.

`degeneracy::core_decomposition` returns a `CoreDecomposition`:

- `core_numbers`, one per node.
- `order`, every node once, in the order the peeling removed them. Core numbers never
  fall along it, and each node has at most `degeneracy` neighbours after it.
- `degeneracy`, the largest core number, or zero for a graph with no nodes.

`CoreDecomposition::core` returns the nodes of the k-core, for k the degeneracy. They end
the order, and each has at least k neighbours among them.

The algorithm is Batagelj and Zaveršnik's peeling, in O(n + m) time for n nodes and m
edges (arXiv:cs/0310049). It holds each node in a `BucketQueue` at its degree among the
nodes not yet removed, and removes a node of least degree, whose core number is that
degree. Each neighbour above that degree moves down by one, and none moves below it.

`campion_graph::BucketQueue` is a crate type of its own, beside `FourAryHeap`. It holds
the items `0..n` at integer priorities up to a maximum fixed up front, moves an item's
priority either way in O(1), and pops from the lowest or the highest end. Each pop scans
from the last end it found, so an order whose priorities move by one at a time takes
linear time in all. Of items with one priority, the one that reached it last comes out
first. Maximum cardinality search, min-degree orders and DSATUR can reuse it.

## Degree

A node's degree counts its distinct neighbours other than itself. Parallel edges and
self-loops add nothing, so the results are those of the simple graph underneath and
match NetworkX's `core_number`. Every result depends only on which pairs of nodes are
joined, so permuting the input edges changes neither the core numbers nor the order.

## Checking a result

`degeneracy::Instance` borrows a `Graph`, and `Instance::check_decomposition` confirms
claimed core numbers, an order and a degeneracy in O(n + m). It reads the graph and shares
nothing with the peeling:

- Each node has at least as many neighbours with a core number no lower than its own as
  its core number. So the nodes with core numbers of k or more form a subgraph of minimum
  degree k, and no core number is too high. The nodes with the largest core number are
  the k-core, which proves the degeneracy at least k.
- Core numbers never fall along the order, and each node has at most its core number of
  neighbours after it. If a node's true core number were higher, the first node of its
  true core in the order would have the rest of that core after it, so its own core
  number would be at least as high, and so would every later node's. So no core number
  is too low, and the order proves the degeneracy at most the largest.
- The degeneracy is the largest core number.

The checker accepts only orders in which core numbers never fall, as every order of the
peeling is, and refuses other degeneracy orders. It rejects a claim with
`degeneracy::Violation`.

## The oracle

`campion_graph::brute_force::core_numbers` tries every set of nodes, and gives each node
the largest minimum degree of a subgraph that a set holding it induces. Above
`MAX_CORE_NODES`, which is 20 nodes, it returns `TooManyCoreNodes` without searching.

## Command line

```sh
cargo run --release -p campion-cli -- graph degeneracy crates/campion-graph/tests/fixtures/tiny-edge.dimacs
```

```text
status: Feasible
summary: 2
assignment: 2 2 0 2 2 3 1 0
```

`campion graph degeneracy` reads a DIMACS `p edge` file, which may be compressed as
`.gz`, `.xz` or `.zst`, and ignores each edge's weight, so an infinite weight is an edge
like any other. The file needs an extension, but any extension will do. The `summary` line
is the degeneracy, a summary, because the problem has no objective. The `assignment` line
gives each node's core number, then the degeneracy order, with nodes counted from zero.
Here nodes 0, 1 and 3 form a triangle through a parallel edge, and node 2 has only a
self-loop, so it comes first with core number 0.

`--json` prints the run record instead of the summary, and `--help` lists the exit
codes. An instance that cannot be read prints an error and exits with code 1. The cost
is a summary, so the status is always feasible, never optimal or infeasible, and the
record has no bound. `statistics.nodes` is zero, because it does not search.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`graph` feature.

```rust
use campion_graph::degeneracy::{Instance, core_decomposition};
use campion_graph::{Graph, NodeId};

// A triangle with a pendant node 3 on node 0.
let graph = Graph::from_edges(4, &[0, 1, 2, 0], &[1, 2, 0, 3])?;

let cores = core_decomposition(&graph);
assert_eq!(cores.core_numbers, [2, 2, 2, 1]);
assert_eq!(cores.degeneracy, 2);
assert_eq!(cores.order[0], NodeId::new(3));
assert_eq!(cores.core().len(), 3);

let instance = Instance::new(&graph);
assert_eq!(instance.check_decomposition(&cores.core_numbers, &cores.order, cores.degeneracy), Ok(()));
```

## Python

`campion.graph` builds a `Graph` from a node count and two arrays of edge ends, and
`core_decomposition` gives the answer of the Rust function. This is the instance of the
Rust example:

```python
from campion import graph

# A triangle with a pendant node 3 on node 0.
triangle = graph.Graph(4, [0, 1, 2, 0], [1, 2, 0, 3])

cores = graph.core_decomposition(triangle)
print(cores.core_numbers, cores.order, cores.degeneracy)
```

```text
[2 2 2 1] [3 0 2 1] 2
```

It returns a `CoreDecomposition`, whose `core_numbers` and `order` are read-only `int64`
arrays and whose `degeneracy` is an `int`. The results match Rust's exactly. Python has
no checker, so to check a result, use the Rust one. A `Digraph` raises `TypeError`. The
solve releases the GIL and runs to completion, so Ctrl-C has no effect until it returns.

## C++

`campion/graph` builds a `Graph` from a node count and two spans of edge ends, and
`core_decomposition` gives the answer of the Rust function. This is the instance of the
Rust example:

```cpp
#include <campion/graph/CoreDecomposition.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

// A triangle with a pendant node 3 on node 0.
const std::array<uint32_t, 4> sources{0, 1, 2, 0};
const std::array<uint32_t, 4> targets{1, 2, 0, 3};

auto triangle = graph::Graph::create(4, sources, targets).ok().value();
auto cores = graph::core_decomposition(*triangle).ok().value();
// cores->core_numbers() holds 2, 2, 2 and 1, cores->order() holds 3, 0, 2 and 1,
// and cores->degeneracy() is 2.
```

It returns a `CoreDecomposition`, whose `core_numbers()` and `order()` are spans of
`uint32_t` that live as long as it does, and whose `degeneracy()` is a `uint32_t`. Rust
has no workspace for the peeling, so neither does C++. The results match Rust's exactly.
C++ has no checker, so to check a result, use the Rust one. The call returns an error
result only as `OrderError::Panic`, when Campion panicked, which is a bug.
`Graph::create` refuses its input with the `GraphError` values that
[Kruskal's page](graph-kruskal.md#c) lists. The solve runs to completion.

## Measured results

These figures come from `benchmarks/graph-degeneracy.toml`, which has a 60-second time
limit. They were measured at commit `27c45e97` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is evidence, so it
is not committed.

```sh
just bench benchmarks/graph-degeneracy.toml > target/graph-degeneracy.jsonl
```

| Instance | Nodes | Edges | Degeneracy | Microseconds |
|---|---:|---:|---:|---:|
| `gnm-16-1.dimacs` | 16 | 64 | 6 | 17.709 |
| `gnm-1000-1.dimacs` | 1,000 | 8,000 | 11 | 461.417 |
| `gnm-50000-1.dimacs` | 50,000 | 400,000 | 11 | 385,900.708 |

All three runs finished with an optimal outcome and no contradiction.

The manifest holds three random graphs with eight edges per node, which gives cores of
several sizes. The first entry's degeneracy comes from the oracle, and the other two are
regression values, the solver's own results, accepted by its checker.

`just crosscheck` compares the degeneracy and every core number with NetworkX's
`core_number` on the same instances.

### Preparation and peeling

`core_decomposition` takes the multigraph and finds each node's distinct neighbours
itself, so the runner's time holds no separate preparation. To weigh peeling over a
precomputed simple adjacency, `crates/campion-graph/tests/preparation_timing.rs` times
building a `SimpleGraph` beside the whole decomposition. It was run at commit `7f19280`,
with the test added, in release mode on the machine above, while other builds held its
1-minute load average between 230 and 510 on its 10 cores. Each figure is the median,
in microseconds, of the medians of eight runs of 11 timings each, with the fastest
timing in brackets. The SNAP graphs are those of
`benchmarks/graph-triangles-public.toml`, decompressed first.

| Instance | Building the simple graph | Decomposition |
|---|---:|---:|
| `gnm-50000-1.dimacs` | 4,933 (3,454) | 9,135 (7,398) |
| `ca-GrQc.txt.gz` | 219 (196) | 398 (387) |
| `ca-HepTh.txt.gz` | 387 (349) | 850 (834) |
| `facebook_combined.txt.gz` | 639 (618) | 1,491 (1,467) |

The decomposition of `gnm-50000-1.dimacs` takes 7 to 9 milliseconds, about 16
nanoseconds per node and edge in the fastest timing, consistent with its O(n + m)
bound, so neither its deduplication nor the bucket queue is a cause to fix. Peeling over a prebuilt `SimpleGraph` would first spend half
the current time building it. The code keeps its peeling. In three runs of the manifest
at the same commit and load, the runner reported 8.5 to 9.2 milliseconds for
`gnm-50000-1.dimacs`. The table above gives 385,900.708 µs for the same graph; the
algorithm's code has not changed since that table's commit, and these runs did not
reproduce that figure, so the table's time for this graph is out of date.
