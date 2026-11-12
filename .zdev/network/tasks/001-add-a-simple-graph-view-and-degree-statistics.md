+++
schema_version = 1
id = "network-001"
key = "simple-view"
area = "network"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = []
+++
# Add a simple-graph view and degree statistics

## Outcome

`campion-graph` gives a reusable deduplicated adjacency view of any `Graph` or `Digraph`, and degree statistics and degree assortativity computed on it, with exact integers and rationals.

## Context

This is the area's first task, and every later measure builds on its view. Read "Terms and settled decisions" and "Testing" in the [brief](../brief.md), especially the multigraph and exactness decisions, and "Settled decisions" and "Testing" in the `graph` [brief](../../graph/brief.md). `Graph` and `Digraph` keep self-loops and parallel edges, each with its own id (`crates/campion-graph/src/lib.rs`, `graph.rs`, `digraph.rs`); `layout.rs` and `mask.rs` show how adjacency and views are stored now. The view drops loops and keeps each neighbour once, in sorted order so that later tasks can intersect neighbour lists, and maps each kept pair back to its input edges so that a weighted measure can take the cheapest parallel edge. These are building blocks with no registry entry or manifest. For the Tier 2 check, add a `campion graph statistics <file> --json` command that prints these values as plain JSON, not a run record, and a section in `benchmarks/crosscheck.py` that runs it on the undirected instances the existing `p edge` manifests materialise and compares with NetworkX's `degree`, `degree_histogram` and `degree_assortativity_coefficient` on the simple graph; `triangles` extends the same command. Oracles go in `campion_graph::brute_force` beside the existing ones, and seeds and property configuration come from `campion-testkit`. An empty graph has an empty degree sequence and histogram, and no minimum, maximum or mean.

## Boundaries

- No registry entry or manifest: these are building blocks, and `campion graph statistics` is not a registered solver.
- Directed degree assortativity is excluded, as the brief records.

## Done when

- [x] The view of a graph or digraph with self-loops and parallel edges holds each distinct neighbour pair once and no loop, in sorted order, and maps each pair to its input edge ids; tests compare it with a brute-force construction on small generated multigraphs.
- [x] Degree sequence, histogram, minimum, maximum and mean degree (the mean as an exact rational) agree with a brute-force oracle, for a `Graph` and for the in- and out-degrees of a `Digraph`, including inputs with loops and parallel edges.
- [x] Degree assortativity of a `Graph` is an exact rational with `i128` numerator and denominator and an f64 convenience, agrees with an oracle written from the definition, and reports the undefined case (a zero denominator, as on a regular graph) and `i128` overflow as errors.
- [x] A property test shows that relabelling nodes permutes the per-node results and leaves the summary values unchanged, exactly.
- [x] Rustdoc on the view states the multigraph semantics the brief settles.
- [x] `campion graph statistics` works on a `p edge` file, and `just crosscheck` compares its degree statistics and assortativity with NetworkX, with no mismatch.

## Validation

- Run `just rust`.
- Run `just crosscheck`.

## Result

campion-graph gains SimpleGraph and SimpleDigraph deduplicated adjacency views with edge-id mapping, degree statistics with exact Ratio means, exact degree assortativity with Undefined and Overflow errors, and a campion graph statistics command cross-checked against NetworkX.

Validation:

- just rust exits 0 (fmt check, clippy -D warnings, workspace tests, rustdoc -D warnings).
- just crosscheck exits 0 with 108 graph-statistics comparisons and 0 mismatches.
- ruff format --check and ruff check pass on benchmarks/crosscheck.py.
