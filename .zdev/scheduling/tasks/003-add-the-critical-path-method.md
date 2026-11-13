+++
schema_version = 1
id = "scheduling-003"
key = "cpm"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["scheduling-002"]
+++
# Add the critical path method

## Outcome

`campion-project-scheduling` gives earliest and latest starts, slack and a critical path, with a certificate, as the solver `project.cpm`, with `campion project cpm`, a manifest and a documentation page.

## Context

This task carries the family through the runner, command line, harness and facade, so copy how `path-search-001` did it: the adapter behind `runner` (`crates/campion-path-search/src/runner.rs`), the family subcommand in `crates/campion-cli/src/main.rs`, the solver match and a generator `Source` variant in `crates/campion-bench/src`, and a facade feature in `crates/campion/Cargo.toml`, off by default until promotion. CPM ignores resources. Lags follow the brief's "Model semantics (2026-11-11)": (i, j, l) means S_j ≥ S_i + l, starts are at least 0, and the earliest starts are longest paths from a source with a zero-weight arc to every activity. Use `campion_path_search::dag_paths::longest_paths` over that network instead of writing a longest-path routine. CPM accepts any lag network whose precedence graph is acyclic, whatever the lag signs; a cyclic network (as maximum lags usually create) gives a typed error that points to `stn`, which handles those projects. The duration is the largest earliest finish. Latest starts are computed against that duration as the horizon, or against the project deadline when one is given; a deadline below the duration is a typed error. The recorded cost is the project duration (brief, "Recorded cost"). The certificate is a chain of tight lags from the source, ending with the final activity's duration, that adds up to the duration, with the earliest starts as potentials. The command line follows the graph brief's "Command line" decision. `crates/campion/tests/registry.rs` derives a crate from its family, so registry entries use the family `project-scheduling`, while solver ids start with `project.` (brief, "Solver ids"). Solver registry entries arrive at promotion, as the graph brief's "Maturity" decision says.

## Done when

- [x] Earliest and latest starts, slack and the critical path match hand-computed values on a textbook fixture, with and without a deadline, and the duration agrees with `campion_path_search::bellman_ford` on generated projects.
- [x] A checker confirms a claimed result from the model alone and rejects tampered starts, slacks and chains.
- [x] A cyclic lag network gives a typed error, an acyclic network with negative lags is accepted, and a deadline below the duration and durations that could overflow give typed errors. A single activity of duration 5 has duration 5 and a certificate that checks.
- [x] A property test shows that permuting the order in which activities are added leaves the duration and the slacks unchanged.
- [x] `campion project cpm` works on a native file, and `benchmarks/project-cpm.toml` holds at least three generated instances of rising size and runs through `campion-bench`.
- [x] `docs/algorithms/project-cpm.md` exists, and with its feature on `campion::project_scheduling` reaches the crate, which stays out of the facade's defaults.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/project-cpm.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-project`.

## Result

Added the critical path method (project.cpm) to campion-project-scheduling: earliest and latest starts, slacks and a critical path via dag_paths::longest_paths, typed errors for cyclic networks, deadlines below the duration and time overflow, an independent i128 checker, a runner adapter, the campion project cpm command, the PrecedenceOnly bench source with benchmarks/project-cpm.toml, the project-scheduling facade feature and docs/algorithms/project-cpm.md.

Validation:

- just rust passed: fmt check, Clippy with -D warnings, workspace tests and docs build
- just bench benchmarks/project-cpm.toml exited 0 with three optimal records
- Independent verification passed at snapshot Wc1b9419f242639e5, including a hand-checked textbook fixture and Bellman-Ford agreement over 40 seeds
