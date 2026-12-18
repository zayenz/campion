+++
schema_version = 1
id = "scheduling-051"
key = "rcpsp-evidence"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Draw deadline and optimality conclusions in the RCPSP heuristic reports

## Outcome

The RCPSP heuristics' library results say whether a valid lower bound proves the deadline infeasible, whether the schedule is proven optimal because its makespan equals the bound, or whether a missed deadline leaves the answer unknown, and the runner adapters only map that result.

## Context

Today the conclusion lives in the runner adapter: `heuristic_report` in `crates/campion-project-scheduling/src/runner.rs:438-470` reports infeasible only when the deadline is below the critical-path duration, unknown when the heuristic's schedule misses the deadline, and feasible otherwise, always with max(LB0, LB1) as the bound and zero nodes. A heuristic schedule that misses the deadline proves nothing, but a valid lower bound above the deadline proves infeasibility, and a checked schedule whose makespan equals the bound proves optimality (brief, "Deadlines and evidence for RCPSP heuristics"). Example: two independent activities of duration 3, each demanding the full capacity of one resource, with deadline 4. The critical-path check passes (duration 3), but LB1 is 6, so no schedule meets the deadline; today the heuristic schedule of makespan 6 misses it and the adapter reports unknown. Compute `lower_bounds::lower_bound` (`crates/campion-project-scheduling/src/lower_bounds.rs:46-76`) before running the scheme, return infeasible at once when it exceeds the deadline, and report optimal when the schedule's makespan equals it. Put this in one library function or result type that `serial_sgs`, `parallel_sgs`, `multipass` and `forward_backward` reports share, so that the planned sampling search (scheduling-052) uses it too.

## Boundaries

- Do not change the schemes, the priority rules or the bounds themselves.
- Leave node accounting to `structure-027`.

## Done when

- [x] On the two-activity example with deadline 4, every RCPSP heuristic reports infeasible without decoding a schedule.
- [x] A project whose heuristic makespan equals max(LB0, LB1) is reported optimal, and a schedule that misses the deadline while the bound is at most the deadline is reported unknown with that bound.
- [x] The runner adapters map the library result without deciding anything themselves, and the existing manifests still run with no contradiction.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/project-multipass.toml`; a dirty-checkout warning is expected here.

## Result

The heuristic runner adapters return outcomes judged against max(LB0, LB1): infeasible when the deadline is below the bound, optimal when the makespan meets it, feasible or unknown otherwise; documented and tested across all four adapters.

Validation:

- just rust exited 0 (fmt, clippy -D warnings, workspace tests, clustering-feature checks, rustdoc -D warnings)
- just bench benchmarks/project-multipass.toml exited 0; all three instances feasible with costs 95, 269 and 1877 matching known best bounds
