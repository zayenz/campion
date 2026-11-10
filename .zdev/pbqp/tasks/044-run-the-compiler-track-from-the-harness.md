+++
schema_version = 1
id = "pbqp-044"
key = "compiler-manifest"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
slice = "compiler-corpus"
blocked_by = ["pbqp-043", "pbqp-038"]
+++
# Run the compiler track from the harness

## Outcome

`benchmarks/pbqp-compiler.toml` fetches a representative subset of the published compiler corpus, and the heuristic, exact and toulbar2 results on it are recorded.

## Context

With the corpus published, the compiler track (Objective and D1 in `brief.md`) becomes measurable. Manifests list instances with a URL and sha256 and never commit the files (D11); follow `benchmarks/pbqp-public.toml`. The subset should span the size distribution the dump task reported, so the later study can compare configurations on real register-allocation graphs, and some instances will time out. The gap-harness task makes `just crosscheck-toulbar2` accept explicit manifests; `benchmarks/toulbar2_crosscheck.py` reports `ok`, `MISMATCH`, `UNPROVEN` and `INEXACT` and exits non-zero unless every instance is `ok`. `known` optima belong only to instances that both campion and toulbar2 prove, as in `benchmarks/pbqp-public.toml`.

## Boundaries

- No solver changes; this task adds manifests and measurements.
- Keep the subset small enough that one run at a 60 s limit finishes in under an hour.

## Done when

- [ ] The subset-selection rule is recorded in the manifest header before any configuration is compared, and every configuration's manifest uses the same instances.
- [ ] `benchmarks/pbqp-compiler.toml` and one manifest per configuration run with `just bench` for `pbqp.rn_llvm` and `pbqp.dfs_bab`.
- [ ] The toulbar2 cross-check runs on the new manifest: every mutually proven result agrees, and a disagreement fails the task. The mutually proven subset is non-empty; `UNPROVEN` and `INEXACT` cases are recorded separately, not as agreement.
- [ ] The task result records, per instance, the heuristic cost, the exact result, nodes and time, and toulbar2's result and time.

## Validation

- Run `just bench` on the new manifests from a clean checkout of the committed change.
- Run the toulbar2 cross-check with the new manifest.
- Run `git diff --check`.
