+++
schema_version = 1
id = "scheduling-011"
key = "forward-backward"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-010"]
+++
# Add forward-backward improvement and the LB0 and LB1 bounds

## Outcome

`project.forward_backward` improves a multipass schedule by forward-backward improvement. Every RCPSP heuristic reports max(LB0, LB1) as its lower bound, and j60 and j120 manifests run forward-backward against PSPLIB's best bounds.

## Context

Read the brief's source Valls, Ballestín and Quintanilla, EJOR 165 (2005). LB0 is the CPM duration, and LB1 is the largest, over resources, of total demand times duration divided by capacity, rounded up. The bound goes in `Outcome::Feasible`'s `lower_bound` (`crates/campion-core/src/solve.rs`), which `campion-bench` compares with a manifest's value. For j60 and j120, PSPLIB publishes the best heuristic solutions (`type=hrs`) and the lower bounds (`type=lb`). Record `best_bound` from the former, and `known.optimum` only where the two meet. Name the instances as archive members, as `psplib-j30` does.

## Done when

- [x] Every forward-backward schedule passes the checker and is no longer than the schedule it started from.
- [x] On small generated projects, LB0 and LB1 never exceed the oracle's optimum, and forward-backward never beats it.
- [x] LB0 and LB1 match hand-computed values on a fixture, and serial, parallel, multipass and forward-backward results all carry max(LB0, LB1).
- [x] `campion project rcpsp --algorithm forward-backward` works. `benchmarks/project-forward-backward-j60.toml` and `benchmarks/project-forward-backward-j120.toml` run through `campion-bench` with no contradiction. `docs/algorithms/project-forward-backward.md` exists.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/project-forward-backward-j60.toml`, `benchmarks/project-forward-backward-j120.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-project`.

## Result

Added forward-backward improvement on top of the multipass schedule (project.forward_backward), the LB0 (CPM) and LB1 (energy over capacity) lower bounds attached to the serial, parallel, multipass and forward-backward results, the CLI --algorithm forward-backward, an experimental algorithms.toml entry, docs, and j60 and j120 manifests with PSPLIB best heuristic makespans as best_bound and known.optimum where the published lower bound meets it.

Validation:

- cargo fmt --check and workspace clippy passed; cargo test --workspace passed through campion-pbqp (including bench manifests, cli rcpsp_runs_forward_backward and the facade registry); cargo test -p campion-project-scheduling and cargo doc -D warnings passed; just bench on the j60 (480) and j120 (600) manifests exited 0 with all records feasible and no contradictions.
