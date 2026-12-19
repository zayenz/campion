+++
schema_version = 1
id = "path-search-026"
key = "ch-evidence"
area = "path-search"
status = "done"
complexity = "advanced"
afk = true
priority = "low"
blocked_by = ["path-search-022"]
+++
# Give contraction hierarchy queries opt-in evidence from the original graph

## Outcome

`contraction_hierarchy::check_query` is documented and listed as a Dijkstra cross-check rather than a certificate, and a caller that needs evidence for a hierarchy answer can request a potential or unreachable set, built by an opt-in bounded search on the original graph, which the point-to-point checker of path-search-022 verifies without searching.

## Context

A hierarchy query searches upward from both ends over original arcs and shortcuts, so its labels do not bound every original arc and cannot serve as a potential (external review of 2026-12-12, section 4A). `check_query` in `crates/campion-path-search/src/contraction_hierarchy/check.rs` reruns `dijkstra::shortest_paths` and compares; the module's "Checking" section (`contraction_hierarchy.rs` about lines 122–147) already calls it a cross-check. path-search-022 adds a checker on `single_source::Instance<i64>` that takes a potential p with p(t) − p(s) = D and p(v) − p(u) ≤ w on every finite arc, or a closed unreachable set. The fallback here: a Dijkstra search on the original graph from the source, stopped once it settles the target, clipped at the target's distance as path-search-022 does for A* with a zero heuristic. It costs up to a full search, so it is opt-in and is not a cheap CH certificate.

## Boundaries

- Leave the hierarchy build and query hot path unchanged; warm queries stay allocation-free.
- The checker never repeats the search; only the opt-in evidence builder searches.
- Do not describe the fallback as a compact or cheap certificate in docs or `docs/conventions.md`.

## Done when

- [x] `check_query` and the conventions table call the hierarchy check a Dijkstra cross-check.
- [x] An opt-in method returns a potential or unreachable set for a hierarchy answer from a bounded search on the original graph, and its docs state the cost.
- [x] Tests pass that evidence through the path-search-022 checker for reachable, unreachable and source-equals-target queries, and the checker refuses a tampered potential.

## Validation

- Run `cargo test -p campion-path-search --locked`.
- Run `just check`.

## Result

Added QueryWorkspace::search_evidence, which runs Dijkstra on the original graph (A* with a zero heuristic) to the last query's target and writes a potential or unreachable set that Instance::check_point_to_point confirms without trusting the hierarchy. Its cost (a full Dijkstra solve) is documented; queries do no extra work. check_query is now documented as a Dijkstra cross-check in its docs, the page and conventions.

Validation:

- Independent verifier PASS: cargo test -p campion-path-search, clippy -D warnings, cargo doc -D warnings, fmt, git diff --check; implementer just check passed.
