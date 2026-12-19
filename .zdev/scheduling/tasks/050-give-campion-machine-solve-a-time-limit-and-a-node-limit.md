+++
schema_version = 1
id = "scheduling-050"
key = "machine-limits"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = []
+++
# Give campion machine solve a time limit and a node limit

## Outcome

`campion machine solve` accepts `--time-limit` and `--node-limit` and passes them to the solvers that honour `Limits`, Carlier's branch and bound and the brute-force oracle, and a committed hard head/tail fixture shows a node limit leaving a real gap between Carlier's lower bound and its makespan.

## Context

`crates/campion-cli/src/machine.rs` sends every algorithm through `solve`, which calls `solve_with_limits` with `Limits::default()` (`crates/campion-cli/src/main.rs:140-148`). So a caller cannot stop Carlier or brute force from the command line, although `runner::Carlier` honours `Limits` and counts each evaluated node (`crates/campion-machine-scheduling/src/runner.rs:47-51`, `:403`) and `CarlierWorkspace` reports `lower_bound`, `is_optimal` and `statistics` (`crates/campion-machine-scheduling/src/unary/carlier.rs:112-131`). Copy `--time-limit SECONDS` and its parser from `crates/campion-cli/src/clique.rs:49-51,85-88`; no command has a node limit yet, so add `--node-limit N` mapped to `Limits::nodes`. The rules ignore `Limits`; the help text names the algorithms that honour the limits. Then find a 1|rj|Lmax instance on which Carlier needs many nodes, for example by searching generator seeds, and commit it under `crates/campion-machine-scheduling/tests/fixtures/`. A schedule that passes the checker proves only feasibility, so the gap must be real: at the chosen node limit the report is feasible with a lower bound strictly below its makespan, and an uncapped run proves the optimum, which lies between the two. The Python and C++ bindings (`scheduling-029`, `scheduling-030`) reuse this fixture.

## Boundaries

- Do not change Carlier's search or the rules' handling of `Limits`.
- Do not add limits to `campion machine intervals`, whose solvers ignore them.

## Done when

- [x] `campion machine solve` accepts `--time-limit` and `--node-limit`, and the help text names the algorithms that honour them.
- [x] A CLI test runs Carlier on the committed hard head/tail fixture with a small node limit and gets a feasible, not optimal, result whose lower bound is below its makespan and whose node count is at most the limit.
- [x] A test runs the same fixture without a limit and gets an optimal result whose makespan is at least the capped run's lower bound.
- [x] A CLI test shows a node limit stops the brute-force oracle without reporting optimal.

## Validation

- Run `just rust`.

## Result

campion machine solve takes --time-limit (shared parse_seconds) and --node-limit; Carlier, brute force and the subset DP run through solve_with_limits, the rules unchanged. New hard-release-lateness.machine fixture (Carlier proves 107 in 244 nodes; node limit 5 gives Feasible 108 with bound 106). Four CLI tests; Carlier and subset-DP docs describe the limits.

Validation:

- Worktree verifier: just rust exit 0; fixture behaviour confirmed with the release binary; doc ordering fix rechecked (git diff --check clean); identical staged diff on main.
