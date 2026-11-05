+++
schema_version = 1
id = "graph-021"
key = "weighted-tools"
area = "graph"
status = "open"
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

- [ ] `--weighted` and `--weighted --max-cardinality` work on a fixture, and `--json` prints the run record.
- [ ] An adapter, a command, a manifest of its own and a documentation page exist. The page covers the two modes.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
