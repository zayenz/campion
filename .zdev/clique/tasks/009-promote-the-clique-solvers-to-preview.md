+++
schema_version = 1
id = "clique-009"
key = "promote"
area = "clique"
status = "done"
complexity = "standard"
afk = true
blocked_by = ["clique-008", "clique-006"]
+++
# Promote the clique solvers to preview

## Outcome

`clique.max_clique`, `clique.max_independent_set` and `clique.min_vertex_cover` are preview algorithms with recorded results and documentation pages, and `campion-clique` is publishable and in the facade's defaults.

## Context

Read Benchmarking and Maturity in `docs/architecture.md` and follow path-search-006. Run each manifest from a clean checkout into `target/`, so that each line names a commit with `dirty` false; results are evidence and are not committed. Each page names a small reference subset of its manifest on which the solver finishes `Optimal`, and states the measured figures, the `Limits` behaviour and how to turn on proof logging. If a gate is not met, fix the gap or report it rather than lowering the gate.

## Done when

- [x] A clean run of every clique manifest gives lines with `dirty` false and no contradiction, and each promoted solver finishes `Optimal` on every instance of its stated reference subset.
- [x] Each solver has a preview entry in `algorithms.toml`, `clique.brute_force` keeps its oracle entry, and the registry test passes.
- [x] `docs/algorithms/` has a page per solver with its reference subset and measured figures, `publish = false` is gone from `campion-clique`, and the facade enables it by default.

## Validation

- Run `just rust`.
- Run `zdev check clique --format json`.

## Result

Promoted maximum clique, maximum independent set and minimum vertex cover to preview: registry entries, facade default feature, publishable campion-clique, and measured algorithm pages.

Validation:

- Clean campion-bench runs of all three clique manifests at 730d683 reproduce the pages' gate; just rust passed; zdev check clique ok; git diff --check clean.
