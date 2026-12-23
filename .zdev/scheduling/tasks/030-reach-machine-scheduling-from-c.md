+++
schema_version = 1
id = "scheduling-030"
key = "machine-cpp"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-028"]
+++
# Reach machine scheduling from C++

## Outcome

Every machine scheduling solver that `scheduling-028` promoted to preview is available from `campion/machine_scheduling`, with the same results as Rust. JPS returns its schedule and its Ω witness, and Carlier returns whether its schedule is proven optimal or only feasible, its lower bound from pending nodes, its node count, and accepts a node limit.

## Context

Follow the `campion/path_search` bridge in `bindings/cpp`. Run `just ffi-generate` and commit the headers. Bindings expose preview algorithms only, so the brute-force oracle, `machine.subset_dp` and any group that `scheduling-028` left experimental stay out. The JPS and Carlier workspaces are opaque handles, reused across calls. The Rust data is already there: `JpsWorkspace::schedule` and `witness` in `crates/campion-machine-scheduling/src/unary.rs`, and `CarlierWorkspace::sequence`, `starts`, `makespan`, `lower_bound`, `is_optimal` and `statistics` in `crates/campion-machine-scheduling/src/unary/carlier.rs`. Use the hard head/tail fixture that `campion machine` uses for Carlier's node limit.

## Done when

- [x] Each exposed solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [x] The generated headers are committed.
- [x] A JPS workspace is created once and solves several instances through its handle, returning its pieces and Ω witness.
- [x] On the hard head/tail fixture with a small node limit, Carlier from C++ reports a feasible, not optimal, schedule with a lower bound below its makespan and the node count the CLI reports.

## Validation

- Run `just check`.

## Result

campion/machine_scheduling exposes the 15 preview machine scheduling solvers from C++, with JpsWorkspace and CarlierWorkspace as reusable handles. The JPS workspace returns its pieces and witness; Carlier takes a node limit and reports status, lower bound and node count.

Validation:

- just check exited 0 at d73c76d4 (ctest 18 of 18, pytest 894 passed)
- just cpp and clippy on campion-ffi exited 0 after the buffer fix at 369df439
- Independent verification: PASS after one correction
