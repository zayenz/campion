+++
schema_version = 1
id = "scheduling-056"
key = "interval-proof"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "low"
blocked_by = ["scheduling-055"]
+++
# Log a VeriPB proof of the weighted interval scheduling optimum

## Outcome

Weighted interval scheduling can write an OPB model and a VeriPB proof of its optimum, derived from the dual certificate, which VeriPB accepts.

## Context

Read ADR 0010 and how `campion-clique` logs proofs behind its `proof` feature with `campion-proof` (`crates/campion-clique/Cargo.toml`, `crates/campion-clique/tests/veripb.rs`). Model: a 0-1 variable per interval, maximise the weighted sum, and for each point that the dual certificate from scheduling-055 uses, an at-most-one constraint over the intervals that contain it. Log the selection as a solution, then derive the objective bound by adding the point constraints multiplied by their dual weights; each interval's coefficient in the sum is at least its weight, so the sum bounds the objective. Demirović et al., CP 2024 (https://doi.org/10.4230/LIPIcs.CP.2024.9) certify dynamic programs this way and are the reference if the plain sum needs more steps. VeriPB runs only through `just veripb`, not in routine checks.

## Boundaries

- Do not add proof logging to other machine scheduling solvers.

## Done when

- [x] Behind a `proof` feature, the solver writes an OPB file and a proof for an instance, and VeriPB accepts the proof on several generated instances, including equal ends and touching intervals, in an ignored test that `just veripb` runs.
- [x] A test shows that a proof claiming a value above the optimum is rejected by VeriPB.

## Validation

- Run `just rust`.
- Run `just veripb`.

## Result

Added a proof feature to campion-machine-scheduling: weighted_intervals::proof::solve writes an OPB model and a VeriPB proof of the optimum. The model is built from the instance alone (an at-most-one constraint per distinct end over the intervals holding end-1, a superset of the certificate's points); the proof is soli plus one pol summing the soli bound, each point constraint times its dual weight and the excess axioms, ending in a contradiction. VeriPB 3.0.2 accepts 30 instances and rejects a soli above the optimum.

Validation:

- Independent verifier PASS: cargo test -p campion-machine-scheduling --all-features (with the pinned proof-text doctest), clippy -D warnings, cargo doc -D warnings, fmt, default-feature build, git diff --check, both ignored VeriPB tests with VeriPB 3.0.2; implementer just rust and just veripb passed.
