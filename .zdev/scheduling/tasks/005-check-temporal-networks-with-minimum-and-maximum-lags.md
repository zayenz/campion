+++
schema_version = 1
id = "scheduling-005"
key = "stn"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["scheduling-003", "scheduling-004"]
+++
# Check temporal networks with minimum and maximum lags

## Outcome

`campion-project-scheduling` decides whether a project's lags are consistent. It gives the earliest starts, or a cycle of lags with positive total as a witness, and the minimal network on request, as `project.stn`, with `campion project stn`, a manifest and a page.

## Context

Read "Recorded cost" and "Model semantics (2026-11-11)" in the brief: (i, j, l) means S_j ≥ S_i + l, starts are at least 0, and the cost is the sum of earliest start times, or `Infeasible`, with the witness in the library result only (graph brief, "Witnesses"). Add a super source with a zero-weight arc to every activity, so that S_j ≥ 0 holds and a cycle is found in every component, connected or not. The earliest starts are the longest paths from that source: run `campion_path_search::bellman_ford::shortest_paths` on the negated weights from the explicit source node, where an inconsistent cycle of lags is a negative cycle. `bellman_ford::potentials`, the all-node potentials routine that `johnson` uses, is `pub(crate)` (`crates/campion-path-search/src/bellman_ford.rs`). The explicit source makes it unnecessary, so do not expose it. Use `campion_path_search::floyd_warshall::shortest_paths` for the minimal network. Map the cycles back to the project's activities and lags. The minimal network is a flag on the one solver (graph brief, "Modes"). The command reads native and `.sch` files. Every manifest instance must be feasible (graph brief, "Benchmarks").

## Done when

- [x] On a consistent network, a checker confirms the earliest starts as feasible and least: it rejects a feasible but non-earliest claimed schedule. On precedence-only projects the starts agree with `project.cpm`.
- [x] An inconsistent network gives a cycle of the project's lags with positive total, which a checker confirms. This includes a network whose inconsistent cycle lies in a component disconnected from the rest. The adapter reports `Infeasible`.
- [x] The minimal network agrees with Bellman-Ford from every activity on generated networks.
- [x] `campion project stn` works on a native file and on an `.sch` file, with and without the minimal network. `benchmarks/project-stn.toml` holds at least three consistent generated instances of rising size and runs through `campion-bench`.
- [x] `docs/algorithms/project-stn.md` exists.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/project-stn.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-project`.

## Result

Add project.stn: Bellman-Ford from a time origin gives the earliest starts or a positive cycle of lags, Floyd-Warshall gives the minimal network on request, with a checker, runner adapter, campion project stn, a benchmark manifest and a docs page.

Validation:

- just rust passed (fmt, Clippy -D warnings, workspace tests, rustdoc -D warnings)
- just bench benchmarks/project-stn.toml passed: three optimal records (845, 14090, 995827) with no contradictions
