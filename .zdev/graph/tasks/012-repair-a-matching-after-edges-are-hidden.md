+++
schema_version = 1
id = "graph-012"
key = "matching-repair"
area = "graph"
status = "done"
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

- [x] With a mask, Hopcroft-Karp ignores hidden nodes and edges.
- [x] After hiding edges, repair gives a matching as large as a fresh solve on the same view, on generated graphs and random mask sequences.
- [x] A test shows repair after one hidden matched edge does less work than a fresh solve, by counting augmentation searches.
- [x] The repair path allocates nothing once warmed up.

## Validation

- Run `just rust`.

## Result

MatchingWorkspace restores a maximum matching after a mask hides nodes or edges, by re-augmenting from its previous matching. Mask and View are new; a stale seed costs only speed.

Validation:

- just rust passed
- just check passed
- just msrv passed
- zdev check graph passed
- git diff --check passed
- Independent verifier passed with no findings: 32,768 successive masked views against an exhaustive oracle and 14,641 seed configurations; the saving test measured one repair search against eight fresh ones
