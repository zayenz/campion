+++
schema_version = 1
id = "network-009"
key = "modularity"
area = "network"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["network-005", "clustering-023"]
+++
# Evaluate modularity and compare partitions

## Outcome

`campion-network` evaluates modularity and CPM exactly for integer weights, generates planted-partition graphs, and compares partitions by NMI and ARI through `campion-clustering`.

## Context

Read "Modularity is exact for integer weights", "Exactness" and "Determinism" in the [brief](../brief.md), and the cpkb entries it cites. With integer weights and a rational resolution γ = p/q (default 1), q·4m²·Q is an integer, with the total weight W in place of m for a weighted graph, so the evaluator returns it exactly in `i128` with an f64 convenience; CPM scaled by q is an integer likewise. Gains, recorded costs and tests downstream use this scaled integer. Modularity, Louvain and Leiden take a `Graph` only; a `Digraph` gives a typed error. Weights must be non-negative integers (a negative weight is a typed error). An empty graph, and a non-empty graph with zero total weight (m = 0 or W = 0), evaluate to 0. These are building blocks for `louvain` and `leiden`, and the independent evaluator their post-conditions use, so they have no registry entry or command. An unweighted input uses the brief's simple-graph view. With weights, state and test how parallel edges and self-loops count; check how NetworkX's `modularity` counts them and say on the page where Campion differs. The stochastic block model and planted-partition generator goes behind a new `generators` feature, seeded by the `campion-testkit` conventions, as in `crates/campion-graph/src/generators.rs`. ARI and NMI come from `campion-clustering` (`clustering-023`; user decision of 2026-11-30, recorded in the clustering brief's "Agreement metrics"), so `campion-network` depends on it; apply them to a partition as a label vector rather than reimplementing them.

## Boundaries

- No registry entry, command or manifest: these are building blocks.

## Done when

- [x] The scaled integers q·4m²·Q (or q·4W²·Q) and q·CPM agree with an evaluator written from the definition in exact rationals, on small generated graphs with integer weights, self-loops and parallel edges, for several rational resolutions including the default 1.
- [x] A partition of the wrong length, and a sum that would overflow `i128`, are errors.
- [x] The planted-partition generator is deterministic for a seed, and a test over many seeds counts edges within and between blocks against the requested probabilities.
- [x] A partition compares with another through `campion-clustering`'s ARI and NMI; identical partitions score 1, and renumbering blocks changes neither.
- [x] A property test shows that relabelling nodes and the partition together leaves the scaled modularity exactly unchanged, and NMI within a stated tolerance.
- [x] A `Digraph`, a negative weight, and an edgeless non-empty graph give the typed errors or the value 0 stated above.

## Validation

- Run `just rust`.

## Result

campion-network evaluates modularity (q·4W²·Q) and CPM (q·CPM) exactly in i128 with f64 conveniences and typed errors, generates planted-partition graphs behind a new generators feature, and re-exports ARI and NMI from campion-clustering; module docs state self-loop and parallel-edge counting and where Campion differs from NetworkX.

Validation:

- just rust passed (fmt, clippy -D warnings, workspace tests, CLI/bench builds, rustdoc -D warnings); campion-network tests/modularity.rs 9/9, tests/planted_partition.rs 4/4 and doctests passed; independent verification passed against snapshot W982c505566ffac19.
