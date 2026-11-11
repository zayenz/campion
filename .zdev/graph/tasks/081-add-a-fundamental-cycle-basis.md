+++
schema_version = 1
id = "graph-081"
key = "cycle-basis"
area = "graph"
status = "open"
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

- [ ] The basis has m - n + c cycles, each a real cycle, independent over GF(2), checked by rank, on generated graphs with parallel edges and self-loops.

## Validation

- Run `just rust`.
