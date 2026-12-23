+++
schema_version = 1
id = "structure-026"
key = "limits-cancellation"
area = "structure"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = ["structure-027", "pbqp-130", "pbqp-136"]
+++
# Add a cooperative cancellation handle beside campion_core::Limits

## Outcome

A caller can stop a running solve from another thread, in Rust, Python or C++, through a cancellation handle that sits beside the small, `Copy` `campion_core::Limits`. The solvers that accept control poll it at bounded intervals and return only complete incumbents.

## Context

`docs/conventions.md` ("Open design points") notes that `campion-core` lists cancellation in its vocabulary while `Limits` (`crates/campion-core/src/solve.rs`) holds only `time` and `nodes` and no solver supports external cancellation. PBQP's observers can already stop a search through a callback, but they cannot signal during setup, which is why `pbqp-136` makes primal-worker setup and nested local searches poll the shared stop.

Design, decided 2026-12-12 after the external review:

- A companion cancellation handle backed by a shared atomic flag. `Limits` stays small and `Copy`; the simple entry points keep their signatures. Interruptible internals take a borrowed control. Put the handle into existing per-solve inputs where a family has them. If a separate overload would spread to every entry point, reconsider a cloneable `Limits` as one deliberate change instead. Never clone the handle per node.
- Python and C++ expose an owned handle that another thread can signal while a solve runs, without calling user code from worker threads. Libraries install no OS signal handlers.
- Solvers poll at safe, bounded intervals and return only complete incumbents. Louvain and Leiden keep the last consistent partition of the original graph, with its exact quality, at a pass boundary. Expensive enumerators may take a caller stop callback where a prefix of the output means something. A polynomial operation with no partial result does not pretend a prefix is a solution.
- Lead with PBQP, through `pbqp-136`'s interruptible setup and `pbqp-130`'s stop reasons, then extend only to solvers whose callers want control. A cancelled run's stop reason follows `pbqp-130`'s record.

## Boundaries

- Deterministic node stops and their statistics stay unchanged when nothing cancels.
- No OS signal handling inside library crates.
- Do not add cancellation to a solver just for uniformity.

## Done when

- [x] `campion-core` provides the cancellation handle and its borrowed control, documented in `solve.rs`, with `Limits` still `Copy`.
- [x] The PBQP solvers, including portfolio setup, poll the control at bounded intervals and return a complete incumbent or `Unknown` when cancelled; tests cancel an active solve from another thread.
- [x] Python and C++ expose an owned handle that can stop a running PBQP solve, with a binding test each.
- [x] `docs/conventions.md` describes the handle and which families honour it, and no longer lists cancellation as an open point.

## Validation

- `cargo test -p campion-core -p campion-pbqp --locked`
- `just check`

## Result

Exact and portfolio PBQP solves take a cancellation handle that another thread can raise; the solve then stops at its next check and returns its valid incumbent and bound. Python and C++ expose the handle, and docs/conventions.md lists which entry points take it.

Validation:

- just rust passed; after the final rebase, workspace clippy, docs and 842 tests of core, pbqp and ffi passed
- just python passed with 897 tests
- Independent verifier: PASS, with 38,840 cancelled results checked and 2,250 proof conclusions sound
