+++
schema_version = 1
id = "structure-033"
key = "summary-role"
area = "structure"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["structure-032"]
+++
# Mark run-record costs that are summaries rather than objectives

## Outcome

A run record says whether its cost is the problem's objective or a summary of the result, and no summary (a DBSCAN noise count, a PageRank iteration count, an STN start sum) is reported as an optimum or ranked as a primal gap. The Python readers in `benchmarks/` read the new schema, and a large integer cost survives the actual reader exactly.

## Context

`crates/campion-runner/src/record.rs` (around line 62) already says that "a problem without an objective, whose cost is a summary such as a count, records `minimise`", but nothing in the record marks such a cost. Examples: `campion-network`'s iterative measures record the iteration count, and `iterated_report` in `crates/campion-network/src/runner.rs` (around lines 1003–1018) maps convergence to `Outcome::Optimal`, so a run that converges in fewer iterations looks like a better optimum; DBSCAN's adapter records the noise count (`crates/campion-clustering/src/runner.rs`, line 91); `Stn` in `crates/campion-project-scheduling/src/runner.rs` records the sum of earliest starts; path-search's single-source adapters record the sum of finite distances.

Decided 2026-12-12 after the external review: give the cost an explicit role, either through an opt-in adapter method whose default is "objective" or through documented per-adapter metadata, recorded in the run record at this schema change. A summary-role record carries no optimisation claim, and `campion-bench` never compares it with an optimum or a best known feasible cost (structure-032 adds the regression kind that summaries use). Iterative numerical methods stop mapping convergence to `Optimal`; their residual stays in the certificate. Polynomial solvers keep their concrete domain outcomes; anytime searches keep `Report`.

This is a schema change under `record.rs`'s versioning rule. `pbqp-130` also changes the schema, adding stop and refusal reasons, migrating the readers and testing a large integer cost; whichever lands second builds on the other's version and extends the same reader test. Migrate every script in `benchmarks/` that reads run records (`pbqp_study.py`, `pbqp_primal.py`, `toulbar2_crosscheck.py`, `pbqp_llvm_corpus.py` and any other) in the same change, and test that an `i128` cost beyond 2^53 passes through the actual Python reader without loss.

Family-owned infeasibility evidence (for example the STN's positive cycle, which `Stn`'s docs say the record has no place for, or flow's infeasible cut) goes on the runner result path with an explicit kind when its first actual consumer appears, leaving `Outcome<C, A, W>` alone. Record that rule in `record.rs`; do not add the field now.

## Boundaries

- Keep `Outcome<C, A, W>` and the existing success fields unchanged.
- No evidence-kind field until a consumer needs one.
- Stop and refusal reasons belong to `pbqp-130`.

## Done when

- [x] The run record carries the cost's role, documented in `record.rs` with a schema version bump, and every adapter whose cost is a summary declares it.
- [x] PageRank, Katz, eigenvector and HITS no longer report `Optimal` because they converged, and a test shows that a summary-role record is never checked against an optimum or best known feasible cost by `campion-bench`.
- [x] The scripts in `benchmarks/` that read run records accept the new schema version, and a test reads a record of that version with an `i128` cost above 2^53 through the actual reader and gets it exactly (extending `pbqp-130`'s test if it already exists).
- [x] `record.rs` states where family-owned infeasibility evidence will go when a consumer needs it.

## Validation

- `cargo test --workspace --locked`
- `just check`

## Result

Run records are now schema version 4 with a cost_role of objective or summary. Thirty adapters whose cost is a count or another summary report it as such, no manifest may claim an optimum for one, and 29 optimum entries in 20 manifests became regression values. The CLI prints summary: N for them, and ADR 0009 states the rule.

Validation:

- independent verifier PASS with no findings: every adapter's cost role judged independently and all agreed; 33 documentation examples reproduced exactly
- just check on the branch: passed (896 Python tests, 18 C++ tests); just rust after the first rebase: 4,433 tests passed
- workspace tests without campion-pbqp and campion-python on a67dec08, benchmarks pytest, then workspace clippy and PBQP runner tests on db6013ff: passed
- just crosscheck stopped at 30 minutes with 111 ok and 0 mismatches; it had run every changed check
