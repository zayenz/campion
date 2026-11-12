+++
schema_version = 1
id = "graph-086"
key = "one-tree-random-spanning-tree"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "low"
blocked_by = []
+++
# Add the 1-tree and Wilson's random spanning tree

## Outcome

Library functions give a minimum 1-tree, the Held-Karp TSP lower-bound structure, and a uniformly random spanning tree by Wilson's algorithm.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). A 1-tree is a minimum spanning tree of the nodes other than a chosen one plus its two cheapest edges, built on Kruskal (`graph-007`); a later TSP family uses it. Wilson's algorithm uses loop-erased random walks from a seed, so results are deterministic per seed. It is a building block, with no registry entry, command or manifest ("Registered or not" in the brief's [Classical toolbox](../brief.md#classical-toolbox-2026-11-11)).

## Done when

- [x] The 1-tree weight agrees with a brute-force oracle on small generated graphs, and a graph without one gives an error.
- [x] Wilson's result is always a spanning tree, repeats for the same seed, and over many seeds hits each of the 16 spanning trees of K4 with frequencies a fixed-seed chi-square test accepts.

## Validation

- Run `just rust`.

## Result

Added minimum_one_tree (Kruskal on the non-special nodes plus the two cheapest special edges) and Wilson's random_spanning_tree with a shared seeded SplitMix64, checked against a brute-force 1-tree oracle and a K4 chi-square test.

Validation:

- just rust passed: fmt check, clippy -D warnings, tests, doctests and rustdoc -D warnings
- Independent verification passed against snapshot W62a32819de0ec1e9 with no findings
