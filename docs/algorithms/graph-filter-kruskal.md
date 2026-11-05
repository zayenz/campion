# Filter-Kruskal's minimum spanning forest

Maturity: on its way to preview. The function is
`campion_graph::spanning::filter_kruskal`, which is its final path, and its id in
run records is `graph.filter_kruskal`. A later task records its benchmark results
and adds its registry entry, so `algorithms.toml` does not list it yet. It has no
Python or C++ interface yet.

## What it does

`spanning::filter_kruskal` takes the same arguments as Kruskal's
`spanning::minimum_spanning_forest` and returns the same `Forest`, with the same
edges and the same total. [Kruskal's page](graph-kruskal.md) describes what they
share: infinite weights, self-loops, parallel edges, the (cost, edge id) tie
rule, errors, totals and the checker.

Kruskal sorts every usable edge. Filter-Kruskal
([Osipov, Sanders and Singler, 2009](https://ae.iti.kit.edu/documents/teaching/algorithm-engineering/ss22/fkruskal.pdf))
splits the edges into a light and a heavy half and finishes the light half first.
Many heavy edges then join nodes that are already connected, so it drops them
without sorting them. Parts of at most 64 edges are sorted and added as in
Kruskal.

It takes O(m log m) time for m edges at worst, and less when it drops many edges.
On random weights the paper gives an expected O(m + n log n log(m/n)). When few
heavy edges can be dropped, it does more work than Kruskal.

The paper picks a random pivot. Campion splits at the exact median of the (cost,
edge id) order instead, with `select_nth_unstable_by`. The order is strict, so
ties cannot unbalance a split. The algorithm needs no seed, and its stack of
waiting parts holds at most about log m entries.

## When to use it

Use it when you have no reason to prefer another algorithm.
[Kruskal's page](graph-kruskal.md#when-to-use-it) compares them all.

## Command line

```sh
cargo run --release -p campion-cli -- graph spanning-forest --algorithm filter-kruskal crates/campion-graph/tests/fixtures/tiny-edge.dimacs
```

```text
status: Optimal
cost: -2
assignment: 1 3
```

## Rust

```rust
use campion_graph::spanning::filter_kruskal;
use campion_graph::{EdgeId, Graph};

let triangle = Graph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;

let forest = filter_kruskal(&triangle, &[4, 1, 2])?;

assert_eq!(forest.edges, [EdgeId::new(1), EdgeId::new(2)]);
assert_eq!(forest.weight, 3);
```

## Benchmarks

`benchmarks/graph-filter-kruskal.toml` holds the instances of
`benchmarks/graph-kruskal.toml`, so the two can be compared. To run it:

```sh
just bench benchmarks/graph-filter-kruskal.toml
```

No measured figures exist yet, because a recorded run must name a clean commit
that already holds the algorithm. The task that promotes the spanning algorithms
records them.
