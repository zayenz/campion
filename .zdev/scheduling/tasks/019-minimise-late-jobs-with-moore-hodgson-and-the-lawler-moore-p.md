+++
schema_version = 1
id = "scheduling-019"
key = "late-jobs"
area = "scheduling"
status = "open"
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

- [ ] Both algorithms agree with the oracle on small generated instances.
- [ ] With unit weights, the dynamic program equals Moore-Hodgson on generated instances.
- [ ] Each refuses instances outside its class with a typed error, and the dynamic program refuses one above its size limit.
- [ ] Both run from `campion machine`, `benchmarks/machine-moore-hodgson.toml` and `benchmarks/machine-lawler-moore.toml` run through `campion-bench`, and each has a page.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/machine-moore-hodgson.toml`, `benchmarks/machine-lawler-moore.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-machine`.
