# Prim's minimum spanning forest

Maturity: preview. The functions are `campion_graph::spanning::prim` and
`campion_graph::spanning::dense_prim`, reached through the facade under
`campion::graph::spanning`, and the id of `prim` in run records is `graph.prim`.
It has no Python or C++ interface yet.

## What it does

`spanning::prim` takes the same arguments as Kruskal's
`spanning::minimum_spanning_forest` and returns the same `Forest`, with the same
edges and the same total. [Kruskal's page](graph-kruskal.md) describes what they
share: infinite weights, self-loops, parallel edges, the (cost, edge id) tie
rule, errors, totals and the checker.

It grows one tree per component from the component's lowest node, each time
taking the least edge that leaves the tree. Infinite edges are absent, so they can
split a component. It compares edges by (cost, edge id), so it reaches the same
unique forest as Kruskal.

The frontier is a `campion_graph::FourAryHeap`, an array heap with four children
per node. It has no decrease-key: an edge goes in when its first end is reached,
and it is skipped on the way out if its other end has been reached since. The heap
therefore holds at most one entry per edge, and `prim` takes O(m log m) time for m
edges. The heap is a public building block, which Dijkstra will also use.

## Dense form

`spanning::dense_prim` takes a node count and a symmetric row-major `n × n` slice
of costs, so a complete graph needs no `Graph`. It takes O(n²) time, with no heap
and no sorting. It returns a `ParentForest`: a parent per node, `None` for the
root of each tree, and the total weight. It is a library function, so it has no
command or solver id.

- An infinite cost forbids its pair, so the result can be a forest.
- The diagonal is ignored, as a self-loop is, but it must hold valid costs.
- `DenseForestError` refuses a slice of the wrong length, NaN or negative
  infinity, and a matrix that is not symmetric. It reports a total that overflows,
  with the rules of [Kruskal's page](graph-kruskal.md#errors).

A matrix has no edge ids, so the (cost, edge id) rule does not apply. A node's
parent is the first reached of its cheapest neighbours, and the next node is the
lowest of the cheapest. The result repeats, but among tied forests it can differ
from Kruskal's. In exact costs the two totals are equal. An `f64` total can differ
by rounding, because `dense_prim` sums in node order and Kruskal in edge id order.

## When to use it

Use `prim` on dense or small graphs, and when weights change between calls,
because it keeps no sort to invalidate. Use `dense_prim` when you already have a
cost matrix. [Kruskal's page](graph-kruskal.md#when-to-use-it) compares them all.

## Command line

```sh
cargo run --release -p campion-cli -- graph spanning-forest --algorithm prim crates/campion-graph/tests/fixtures/tiny-edge.dimacs
```

```text
status: Optimal
cost: -2
assignment: 1 3
```

## Rust

```rust
use campion_graph::NodeId;
use campion_graph::spanning::{dense_prim, prim};
use campion_graph::{EdgeId, Graph};

let triangle = Graph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
let forest = prim(&triangle, &[4, 1, 2])?;
assert_eq!(forest.edges, [EdgeId::new(1), EdgeId::new(2)]);

let costs = [
    0, 4, 2,
    4, 0, 1,
    2, 1, 0,
];
let forest = dense_prim(3, &costs)?;
assert_eq!(forest.parents, [None, Some(NodeId::new(2)), Some(NodeId::new(0))]);
assert_eq!(forest.weight, 3);
```

## Measured results

`benchmarks/results/graph-prim.jsonl` holds the recorded runs of
`benchmarks/graph-prim.toml`, which has a 60-second time limit. They were
measured at commit `92d57649` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one
run of each instance. To regenerate them, run this from a clean checkout, and
write outside the repository so that the lines do not say the checkout was
dirty.

```sh
just bench benchmarks/graph-prim.toml > /tmp/graph-prim.jsonl
mv /tmp/graph-prim.jsonl benchmarks/results/
```

| Instance | Forest edges | Weight | Microseconds |
|---|---:|---:|---:|
| `gnm-10-1` | 9 | -1770 | 2.792 |
| `gnm-1000-1` | 999 | -706684 | 448.208 |
| `gnm-50000-1` | 49,980 | -34937715 | 35,776.000 |

`benchmarks/graph-prim.toml` holds the instances of
`benchmarks/graph-kruskal.toml`, so the two can be compared with
[Kruskal's figures](graph-kruskal.md#measured-results). All three runs finished
with an optimal outcome and no contradiction, and each returned the same edges as
Kruskal. On the two larger graphs, which are sparse, `prim` took longer than
Kruskal and Filter-Kruskal. `dense_prim` has no solver id, so it was not
measured.
