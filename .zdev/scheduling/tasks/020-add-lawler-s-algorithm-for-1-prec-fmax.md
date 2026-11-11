+++
schema_version = 1
id = "scheduling-020"
key = "lawler-fmax"
area = "scheduling"
status = "open"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["scheduling-018"]
+++
# Add Lawler's algorithm for 1|prec|fmax

## Outcome

Lawler's backward algorithm solves 1|prec|fmax for the cost functions the model represents, as `machine.lawler`, with a command, a manifest and a page.

## Context

See Brucker and Pinedo in the brief's sources. fmax costs are weighted lateness or step tables (brief, "Model semantics (2026-11-11)"); Lmax is weighted lateness with every w_j = 1.

## Done when

- [ ] The algorithm agrees with the oracle on small generated instances with precedences, for weighted lateness and for step-table costs.
- [ ] Without precedences, its Lmax equals EDD's.
- [ ] It refuses release dates, parallel machines and other objectives with typed errors.
- [ ] It runs from `campion machine`, `benchmarks/machine-lawler.toml` runs through `campion-bench`, and it has a page.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/machine-lawler.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-machine`.
