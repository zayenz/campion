+++
schema_version = 1
id = "graph-081"
key = "cycle-basis"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "low"
blocked_by = []
+++
# Add a fundamental cycle basis

## Outcome

A library function gives a fundamental cycle basis of a graph as edge ids.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). A fundamental basis comes from a spanning forest: one cycle per non-tree edge, as edge ids. Parallel edges and self-loops are cycles of length two and one here; document that. The minimum cycle basis stays excluded ("Algorithm set" in the brief). It is a building block, with no registry entry, command or manifest ("Registered or not" in the brief's Classical toolbox).

## Done when

- [x] The basis has m - n + c cycles, each a real cycle, independent over GF(2), checked by rank, on generated graphs with parallel edges and self-loops.

## Validation

- Run `just rust`.

## Result

Added campion_graph::fundamental_cycles, which returns a fundamental cycle basis as edge ids: one cycle per non-tree edge of a breadth-first spanning forest, with parallel edges and self-loops documented as cycles of two and one edges.

Validation:

- just rust exited 0 (fmt check, Clippy -D warnings, workspace tests, rustdoc -D warnings); the property test checks m - n + c cycles, each a closed walk with no repeated edge or node, with full GF(2) rank on generated multigraphs with self-loops and parallel edges.
