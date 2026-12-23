+++
schema_version = 1
id = "path-search-027"
key = "road-benchmark"
area = "path-search"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Measure point-to-point routing on DIMACS road networks

## Outcome

A recorded measurement on Rome99 and one US regional road graph from the 9th DIMACS Implementation Challenge gives contraction hierarchy build time, size and shortcuts, and query latency for local and long pairs through the hierarchy, bidirectional Dijkstra, A* and Dijkstra, plus one reverse Dijkstra against per-pair queries for batches to a single target.

## Context

The only routing figures are on generated grids: `docs/algorithms/path-search-contraction-hierarchy.md` (about lines 270–288) reports a 38.56 s build and 246.2 µs hierarchy queries against 7.874 ms for Dijkstra stopped at the target on a 317 × 317 grid, a break-even near 5,100 queries. That justifies repeat-query work but does not predict road networks (external review of 2026-12-12, section 4B). The DIMACS 9 graphs (https://diag.uniroma1.it/~challenge9/download.shtml) are `.gr` files in the `p sp` format that `campion-graph`'s DIMACS reader already reads; Rome99 has 3,353 nodes and 8,870 arcs, and USA-road-d.NY or USA-road-d.BAY is a suitable regional graph. Start from the divan bench in `crates/campion-path-search/benches/contraction_hierarchy.rs`, which already times hierarchy and Dijkstra queries on fixed pairs, and from the manifest fetch support in `campion-bench`. `ContractionHierarchy::shortcut_count` exists; size in bytes may need a counting allocator or a small size method. The A* adapter's zero heuristic measures a Dijkstra baseline, not A*; label it so, and add a coordinate heuristic from the challenge's `.co` files only if it passes `AStarWorkspace`'s consistency check. The follow-up task on repeated A* queries and landmarks uses these figures.

## Boundaries

- Fetch the graphs by URL and checksum into ignored storage; do not commit them.
- Keep timings out of CI. Run the timed contenders serially on a quiet machine.
- Keep contraction hierarchies integer-only; no customisable hierarchies or new preprocessing knobs.

## Done when

- [x] A reproducible command fetches the two graphs with pinned checksums and runs the measurements.
- [x] The recorded figures separate build time, hierarchy bytes and shortcut count from query latency, and report local pairs (targets among the first few hundred nodes a Dijkstra search from the source settles) apart from long random pairs, for the hierarchy, bidirectional Dijkstra, A* (with the heuristic named) and Dijkstra stopped at the target.
- [x] For a batch of sources to one target, one reverse Dijkstra plus lookups is timed against per-pair queries.
- [x] Every answer timed is first checked to agree with Dijkstra, and the documentation records the figures with commit, machine, compiler and the break-even query counts.

## Validation

- Run the measurement command once end to end.
- Run `just check` if repository code changes, otherwise `git diff --check`.

## Result

Added just road-benchmark, which fetches Rome99 and USA-road-d.NY with pinned checksums and times contraction hierarchies, bidirectional Dijkstra, A* and stopped Dijkstra on local pairs, long pairs and batches, plus ContractionHierarchy::heap_bytes and the documented figures with break-even counts.

Validation:

- just check passed before the final rebase
- cargo test and clippy for campion-path-search and cargo fmt --check passed on current main
- Independent verifier: PASS after one docs correction; figures recomputed from the raw output
