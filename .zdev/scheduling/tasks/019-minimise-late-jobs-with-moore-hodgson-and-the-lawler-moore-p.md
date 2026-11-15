+++
schema_version = 1
id = "scheduling-019"
key = "late-jobs"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["scheduling-018"]
+++
# Minimise late jobs with Moore-Hodgson and the Lawler-Moore program

## Outcome

Moore-Hodgson solves 1‖ΣUj and the Lawler-Moore dynamic program solves 1‖ΣwjUj, as `machine.moore_hodgson` and `machine.lawler_moore`, with commands, manifests and pages.

## Context

See Brucker and Pinedo in the brief's sources. The dynamic program is pseudo-polynomial in Σpj, so it checks the table size on entry and refuses an instance above a stated size. The recorded cost is the number, or the total weight, of late jobs.

## Done when

- [x] Both algorithms agree with the oracle on small generated instances.
- [x] With unit weights, the dynamic program equals Moore-Hodgson on generated instances.
- [x] Each refuses instances outside its class with a typed error, and the dynamic program refuses one above its size limit.
- [x] Both run from `campion machine`, `benchmarks/machine-moore-hodgson.toml` and `benchmarks/machine-lawler-moore.toml` run through `campion-bench`, and each has a page.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/machine-moore-hodgson.toml`, `benchmarks/machine-lawler-moore.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-machine`.

## Result

Moore-Hodgson solves 1||sum Uj and the Lawler-Moore dynamic program solves 1||sum wjUj as machine.moore_hodgson and machine.lawler_moore, with typed class and table-size refusals, campion machine commands, bench manifests and documentation pages.

Validation:

- Proptests in tests/late_jobs.rs agree with brute_force on 0-7 job instances, and the dynamic program matches Moore-Hodgson with unit weights on up to 40 jobs
- just rust exited 0 (fmt, clippy -D warnings, workspace tests, CLI tests, manifest tests, doctests, rustdoc -D warnings)
- just bench on benchmarks/machine-moore-hodgson.toml and benchmarks/machine-lawler-moore.toml exited 0 with no contradictions against known optima
