+++
schema_version = 1
id = "network-016"
key = "promote-graph-measures"
area = "network"
status = "done"
complexity = "routine"
afk = true
priority = "high"
blocked_by = ["network-002", "network-004", "network-003"]
+++
# Promote triangles and k-truss to preview

## Outcome

`graph.triangles` and `graph.k_truss` are preview algorithms: their results are recorded and `algorithms.toml` says so.

## Context

Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `path-search-006` did this. Run each of their manifests from a clean checkout, including the fetch-only `benchmarks/graph-triangles-public.toml`, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. If a gate is not met, fix the gap or report it, rather than lowering the gate. `campion-graph` is already published and a facade default, so no feature or `publish` change is needed.

## Done when

- [x] A clean run of every triangles and k-truss manifest gives lines with `dirty` false and no contradiction.
- [x] Each solver has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [x] The documentation pages state the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `just crosscheck`.
- Run `zdev check network --format json`.

## Result

graph.triangles and graph.k_truss are preview algorithms: algorithms.toml has preview entries citing Ortmann and Brandes 2014 and Wang and Cheng 2012, both modules are checked in the registry test, and both doc pages record measured results at commit 01719130 with hardware, reproduce commands and tables.

Validation:

- Clean-checkout just bench on graph-triangles, graph-triangles-public and graph-k-truss manifests: every line dirty false, optimal, no contradiction, counts match documented figures
- just rust exit 0, registry consistency test passes
- Focused crosscheck of k-truss, triangles and triangles-public manifests against NetworkX: 0 mismatches (full just crosscheck reached 86 ok, 0 mismatches before the time limit)
- zdev check network --format json status ok
- git diff --check clean
