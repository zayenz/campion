+++
schema_version = 1
id = "scheduling-022"
key = "unrelated-completion"
area = "scheduling"
status = "done"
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

- [x] The result agrees with the oracle on small generated unrelated-machine instances, and its potentials pass `DenseInstance::check_potentials`.
- [x] Release dates, precedences, preemption, other objectives and values that could overflow are refused with typed errors.
- [x] It runs from `campion machine`, `benchmarks/machine-assignment.toml` runs through `campion-bench`, and it has a page.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/machine-assignment.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-machine`.

## Result

R||sum Cj solved by reduction to a dense minimum assignment over k*p_ij slot costs as machine.assignment, with the assignment's potentials as certificate, typed refusals outside the class, a campion machine command, the machine-assignment benchmark manifest and an algorithm page.

Validation:

- just rust passed (fmt, clippy -D warnings, workspace tests, clustering-experimental clippy and tests, cargo doc -D warnings)
- just bench benchmarks/machine-assignment.toml exited 0; all three records match their known optima
