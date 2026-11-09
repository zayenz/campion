+++
schema_version = 1
id = "pbqp-029"
key = "promote-exact"
area = "pbqp"
status = "done"
complexity = "routine"
afk = true
priority = "normal"
slice = "exact"
blocked_by = ["pbqp-028"]
+++
# Promote the exact solver to preview

## Outcome

`pbqp.dfs_bab` is registered at preview with recorded results.

## Context

Follow the precedent: `path-search-006` (`.zdev/path-search/tasks/006-promote-path-search-to-preview.md`) and the Maturity and Benchmarking sections of `docs/architecture.md`. ADR 0009 needs one manifest per solver id. Run each manifest from a clean checkout, writing results to `target/`; results are evidence and are not committed, and the documentation page states the figures and their commit. If a gate is not met, fix the gap or report it rather than lowering the gate. The S2 exit criterion in `.zdev/pbqp/brief.md` also asks for the toulbar2 gap baseline, which the toulbar2-crosscheck task recorded.

## Boundaries

- Do not commit benchmark result files.

## Done when

- [x] A clean run of each exact manifest gives lines with `dirty` false and no contradiction.
- [x] `pbqp.dfs_bab` has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and a `docs/algorithms/` page states the measured figures and the toulbar2 baseline.

## Validation

- Run `just check`.
- Run `zdev check pbqp`.

## Result

Registered pbqp.dfs_bab at preview: algorithms.toml entry (module campion_pbqp::exact), campion_pbqp::exact in the registry test's checked modules, and docs/algorithms/pbqp-dfs-bab.md with what it does, when to use it, the CLI example, measured figures and the toulbar2 baseline. Clean runs of benchmarks/pbqp-dfs-bab.toml and benchmarks/pbqp-public.toml at b1aac862 (Apple M1 Max, 60 s): all 24 lines dirty false, no contradiction, proven optima; CELAR6-SUB0 0.470 s and CELAR7-SUB0 0.921 s, the rest at most about 1 ms. toulbar2 is about 20 and 40 times faster on the CELAR instances; CELAR6-SUB1, cap131 and example remain unproven by campion at 60 s. Also fixed the stale 'pbqp solve' help text. Open note for the S2 exit: run records carry the assignment, not the lower-bound certificate, and campion-bench does not check certificates (checked in unit tests).

Validation:

- just check (Rust; just python cpp with expanded permissions: 491 Python and 6 C++ tests)
- clean-worktree runs of both exact manifests at b1aac862; just crosscheck-toulbar2 0 failures
- zdev check pbqp; git diff --check
- verifier gpt-6.1-sol pass after one doc correction (certificate and determinism wording)
