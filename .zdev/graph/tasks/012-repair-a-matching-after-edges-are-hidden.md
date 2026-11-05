+++
schema_version = 1
id = "graph-012"
key = "matching-repair"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-011"]
+++
# Repair a matching after edges are hidden

## Outcome

A matching workspace restores a maximum matching after edges are hidden by a mask, by re-augmenting from its previous matching rather than starting again.

## Context

This is the embedded use that alldifferent propagators need: see "Incremental and embedded use" in [matching.md](../background/matching.md) and section 6 of [representation.md](../background/representation.md). This task introduces `Mask`, the brief's small bitset, and an edge and node view argument. A stale previous matching is only a seed, so it affects speed and never correctness.

## Done when

- [ ] With a mask, Hopcroft-Karp ignores hidden nodes and edges.
- [ ] After hiding edges, repair gives a matching as large as a fresh solve on the same view, on generated graphs and random mask sequences.
- [ ] A test shows repair after one hidden matched edge does less work than a fresh solve, by counting augmentation searches.
- [ ] The repair path allocates nothing once warmed up.

## Validation

- Run `just rust`.
