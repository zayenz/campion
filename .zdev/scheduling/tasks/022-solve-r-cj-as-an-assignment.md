+++
schema_version = 1
id = "scheduling-022"
key = "unrelated-completion"
area = "scheduling"
status = "open"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["scheduling-018"]
+++
# Solve R‖ΣCj as an assignment

## Outcome

R‖ΣCj is solved by reduction to an assignment, with the assignment's potentials as the certificate, as `machine.assignment`, with a command, a manifest and a page.

## Context

Each job goes to a slot (machine i, k-th position from the end), at cost k·pij (Brucker). Solve it with `campion_graph::assignment::dense_minimum_assignment` (`crates/campion-graph/src/assignment.rs`), whose row and column potentials `DenseInstance::check_potentials` accepts as the certificate. Check the range of k·pij on entry (brief, "Time and costs"). Identical machines are a special case and are accepted.

## Done when

- [ ] The result agrees with the oracle on small generated unrelated-machine instances, and its potentials pass `DenseInstance::check_potentials`.
- [ ] Release dates, precedences, preemption, other objectives and values that could overflow are refused with typed errors.
- [ ] It runs from `campion machine`, `benchmarks/machine-assignment.toml` runs through `campion-bench`, and it has a page.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/machine-assignment.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-machine`.
