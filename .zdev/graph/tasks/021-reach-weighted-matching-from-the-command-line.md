+++
schema_version = 1
id = "graph-021"
key = "weighted-tools"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-020"]
+++
# Reach weighted matching from the command line

## Outcome

`campion graph matching --weighted` solves a `p edge` file by the weighted blossom, `--max-cardinality` selects the second mode, and a manifest and a documentation page exist.

## Context

Follow the path `kruskal` set. The solver is `graph.weighted_blossom`, and its manifest measures maximum weight mode, as "Modes" in the [brief](../brief.md) says. The record's cost is the matching's weight. Say on the page that `f64` gives a valid matching that may be suboptimal, per "Halving" in the [brief](../brief.md). Choose manifest sizes that finish in the set's time limit, and note how the O(n³) form behaves as size grows.

## Done when

- [x] `--weighted` and `--weighted --max-cardinality` work on a fixture, and `--json` prints the run record.
- [x] An adapter, a command, a manifest of its own and a documentation page exist. The page covers the two modes.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.

## Result

campion graph matching --weighted and --weighted --max-cardinality solve a p edge file, with the WeightedBlossom adapter, a manifest of rings of 5-cliques, and a page covering both modes. Of the full review's two findings, proof claims on the page were qualified. The request to record duals and the barrier was overturned: the brief says a results line holds edge ids, and the other matching adapters keep their proofs in the library, so only the untrue 'no place for' wording changed. A fresh recheck agreed.

Validation:

- just rust passed
- just bench benchmarks/graph-weighted-blossom.toml: all optimal, no contradiction (dirty warning expected)
- just check passed
- just msrv passed
- zdev check graph passed
- git diff --check passed
- Focused recheck passed, snapshot compare equal:true
