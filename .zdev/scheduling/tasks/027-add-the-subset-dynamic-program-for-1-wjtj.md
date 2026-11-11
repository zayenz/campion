+++
schema_version = 1
id = "scheduling-027"
key = "subset-dp"
area = "scheduling"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-018"]
+++
# Add the subset dynamic program for 1‖ΣwjTj

## Outcome

An exact dynamic program over job subsets solves 1‖ΣwjTj on small instances, as `machine.subset_dp`, with a command, a manifest and a page. It is the oracle for later weighted-tardiness solvers.

## Context

The program takes O(2^n·n) time and O(2^n) memory. Above a stated job count it ends `Unknown` without allocating its table rather than failing. Tanaka's SSDP, the solver for large instances, is a later item in the brief.

## Done when

- [ ] The program agrees with the oracle on small generated instances, and permuting the input order leaves the optimum unchanged.
- [ ] Above its job-count limit it ends `Unknown` without allocating its table, and it refuses release dates, precedences, parallel machines and other objectives with typed errors.
- [ ] It runs from `campion machine`, `benchmarks/machine-subset-dp.toml` holds generated instances of rising size up to its limit and runs through `campion-bench`, and it has a page.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/machine-subset-dp.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-machine`.
