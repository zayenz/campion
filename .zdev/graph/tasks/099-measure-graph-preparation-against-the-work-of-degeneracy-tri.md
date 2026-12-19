+++
schema_version = 1
id = "graph-099"
key = "graph-preparation-cost"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Measure graph preparation against the work of degeneracy, triangles and k-truss

## Outcome

Degeneracy, triangle counting and k-truss each have a measurement that separates graph preparation from the algorithm's own work, and either a local fix for a cause found, or a recorded negative result.

## Context

The last rows of `docs/algorithms/graph-degeneracy.md`, `graph-triangles.md` and `graph-k-truss.md` report 386, 264 and 1,553 ms on `gnm-50000-1.dimacs` (50,000 nodes, 400,000 edges, 670 triangles), which looks slow for near-linear algorithms on a graph that size. In `crates/campion-graph/src/runner/measures.rs:40–41,75–76` the triangle and truss timers include `SimpleGraph::new`, whose adjacency builder (`crates/campion-graph/src/simple.rs:181–203`) starts from empty vectors and grows them by push. Degeneracy's timer (`runner/parameters.rs`, `BatageljZaversnik`) covers only `core_decomposition` (`crates/campion-graph/src/degeneracy.rs:99–125`), which peels from the multigraph `Graph`, recomputing distinct neighbours through `chunk_by` on every scan. No shared cause is proven.

Time separately, in release mode, `SimpleGraph::new`, warmed triangle and truss work on a prebuilt `SimpleGraph`, and peeling, on the seeded 50,000-node graph and on the SNAP cases of `benchmarks/graph-triangles-public.toml` (fetched into the bench cache, not committed). campion-graph has no divan benches; add one following `crates/campion-path-search` if that is the simplest way, otherwise a short release-mode timing test that is ignored by default. Count allocations in `SimpleGraph::new` before changing its layout. If conversion dominates, pre-size the flat arrays (the edge count bounds every one of them) and let a caller that computes several measures build the simple view once. If peeling dominates, compare the bucket queue with Batagelj and Zaveršnik's contiguous bin and position arrays (arXiv cs/0310049) over a precomputed simple adjacency. If neither cause holds, keep the code and record the figures. The external review of 2026-12-12 proposed this as a cheap experiment, with a negative result acceptable.

## Boundaries

- Do not redesign paired arc ids, add a graph trait or change any result.
- Change code only where the measurement names the cause.

## Done when

- [x] Each of the three documentation pages states, for the 50,000-node graph and the SNAP cases, the time of preparation and of the algorithm's work separately, with the commit.
- [x] Any change made shows a lower time in the same measurement, and the three manifests still run without contradiction; or the pages state that no change was justified and why.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/graph-triangles.toml`; a dirty-checkout warning is expected here.

## Result

Measured SimpleGraph preparation separately from degeneracy, triangle and k-truss work with an ignored release-mode timing test; preparation costs at most about a tenth of the work (fastest timings) and peeling is linear, so no library change was justified; the three pages state the figures, commit and load, and mark their older gnm-50000 table times as unreproduced. Follow-up: k-truss work is 4-7x triangle counting because it intersects full neighbour lists twice.

Validation:

- just rust; cargo test and clippy -p campion-graph; just bench benchmarks/graph-triangles.toml (no contradiction); git diff --check; independent verifier PASS after one prose correction.
