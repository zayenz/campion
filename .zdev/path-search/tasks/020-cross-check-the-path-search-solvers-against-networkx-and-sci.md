+++
schema_version = 1
id = "path-search-020"
key = "crosscheck"
area = "path-search"
status = "done"
complexity = "standard"
afk = true
priority = "low"
blocked_by = ["network-005"]
+++
# Cross-check the path-search solvers against NetworkX and SciPy

## Outcome

`just crosscheck` compares every preview path-search solver with an external reference on its manifest's instances.

## Context

The preview gate asks for cross-check tests, and `benchmarks/crosscheck.py` has cases for `graph.*` solvers only; it raises on a manifest whose solver it has no case for, so path-search manifests are outside its run. `network-005` first extends the script beyond `graph-*.toml` manifests and the hard-wired `campion graph` command; build on that. References: SciPy's `csgraph` or NetworkX for Dijkstra, Bellman-Ford, Floyd-Warshall, Johnson and DAG paths; the contraction hierarchy compares with Dijkstra distances; the minimum mean and ratio cycles compare with Karp's algorithm in NetworkX if it has one, and otherwise say so in the script. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Done when

- [x] `benchmarks/crosscheck.py` has a case for each preview `path-search.*` id, and `just crosscheck` runs the path-search manifests with no mismatch.
- [x] The architecture's tier 2 paragraph names path search beside graph.

## Validation

- Run `just crosscheck`.

## Result

Extended the cross-check script to cover all eleven preview path-search solvers against NetworkX and SciPy, reading arcs through Iris, proving min-mean and min-ratio cycles optimal by a certificate check, and updated the architecture's tier 2 paragraph.

Validation:

- just crosscheck exited 0 with 0 mismatches; all 48 path-search lines ok
- git diff --check clean
- ruff format --check and ruff check pass on benchmarks/crosscheck.py
