+++
schema_version = 1
id = "pbqp-044"
key = "compiler-manifest"
area = "pbqp"
status = "done"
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

- [x] The subset-selection rule is recorded in the manifest header before any configuration is compared, and every configuration's manifest uses the same instances.
- [x] `benchmarks/pbqp-compiler.toml` and one manifest per configuration run with `just bench` for `pbqp.rn_llvm` and `pbqp.dfs_bab`.
- [x] The toulbar2 cross-check runs on the new manifest: every mutually proven result agrees, and a disagreement fails the task. The mutually proven subset is non-empty; `UNPROVEN` and `INEXACT` cases are recorded separately, not as agreement.
- [x] The task result records, per instance, the heuristic cost, the exact result, nodes and time, and toulbar2's result and time.

## Validation

- Run `just bench` on the new manifests from a clean checkout of the committed change.
- Run the toulbar2 cross-check with the new manifest.
- Run `git diff --check`.

## Result

Added the compiler track: benchmarks/pbqp-compiler.toml (pbqp.dfs_bab) plus pbqp-compiler-rn-llvm, -wdeg, -fdac and -edac with identical instances. Its header records the selection rule, set before any comparison: 30 of the 322 corpus v1 subset graphs at evenly spaced node-count ranks (round(i*321/29)), from 1 node to 4,118 (sqlite3VdbeExec.1). URLs are pinned to release v1, with the sha256 of each .zst. benchmarks/toulbar2_crosscheck.py gains a fallback for LLVM graphs: when both .cfn (labels such as GR64:%0) and .wcsp (decimal scale) refuse, it writes .pbqp with the labels stripped and converts that to .cfn, keeping costs exact. Results at 60 s: all four exact configurations prove the same 25 instances at the root and time out on the same 5 (ecjpake_zkp_write, mpi_miller_rabin, convertToWithoutRowidTable, sqlite3GenerateConstraintChecks, BZ2_compressBlock.2). PAR2 is about 20.15 s for each; wdeg searches 4-50x fewer nodes on the timeouts and finds 26 against 27 on BZ2_compressBlock.2. pbqp.rn_llvm matches all 25 optima. toulbar2 cross-check: 25 ok, 0 MISMATCH, 0 INEXACT, 5 UNPROVEN (toulbar2 does not prove them either); the 25 mutually proven optima are recorded as known. Per-instance results are in target/pbqp-044/. Observation for pbqp-045: on this subset, ordering and consistency change node counts but not the proven count or PAR2.

Validation:

- just bench on all five manifests: 30 records each, 0 contradictions
- just crosscheck-toulbar2 benchmarks/pbqp-compiler.toml: 25 ok, 0 MISMATCH, 0 INEXACT, 5 UNPROVEN
- just check and git diff --check passed
- Codex verifier full review passed, reproducing the bench and cross-check results
