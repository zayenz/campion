+++
schema_version = 1
id = "graph-040"
key = "treewidth-generators"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Add k-tree, chordal and series-parallel generators

## Outcome

Seeded generators give k-trees, partial k-trees, random chordal graphs and series-parallel graphs, and manifests can name them as sources.

## Context

These are the oracles of stage G9 in the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11): a k-tree has treewidth exactly k, a partial k-tree at most k, a chordal graph has a perfect elimination order, and a series-parallel graph has treewidth at most 2. `degeneracy`, `chordal` and `tree-decomposition` test against them and their manifests use them. Follow `crates/campion-graph/src/generators.rs`: seeded, deterministic, behind the `generators` feature, with `GeneratorError` on bad parameters, and tests in `crates/campion-graph/tests/generators.rs`. Add each as a manifest source in `crates/campion-bench/src/manifest.rs`, beside `gnm` and `ring_of_cliques`.

## Done when

- [ ] A k-tree on n nodes has k(k+1)/2 + (n - k - 1)k edges, and repeatedly deleting a degree-k node whose neighbours form a clique reduces it to a clique of k + 1 nodes.
- [ ] A partial k-tree is a subgraph of the k-tree generated from the same seed and size.
- [ ] Repeatedly deleting a simplicial node empties every random chordal graph.
- [ ] Series and parallel reductions reduce every series-parallel graph to a single edge.
- [ ] Each generator gives the same graph for the same seed, refuses invalid parameters with an error, and can be named as a manifest source.

## Validation

- Run `just rust`.
