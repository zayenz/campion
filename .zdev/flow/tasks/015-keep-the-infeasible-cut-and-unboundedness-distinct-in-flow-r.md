+++
schema_version = 1
id = "flow-015"
key = "record-flow-evidence"
area = "flow"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["flow-014", "structure-033"]
+++
# Keep the infeasible cut and unboundedness distinct in flow run records and the CLI

## Outcome

A flow run record and `campion flow` output distinguish an infeasible network with its Hoffman cut, an unbounded network with its feasible base flow and negative infinite-capacity cycle, and malformed input, and can carry the cut or the cycle as evidence on request.

## Context

Today `recorded_outcome` (`crates/campion-flow/src/runner.rs:~247-258`) maps `FlowOutcome::Infeasible(cut)` to a bare `Outcome::Infeasible`, losing the cut, and maps `FlowOutcome::Unbounded` to the error `Unbounded`, which the runner and `campion flow` report with the exit code and JSON shape of invalid input. `campion_core::Outcome::Infeasible` has no payload (`crates/campion-core/src/solve.rs:131,168-172`) and `Status` has no unbounded case.

This changes the 2026-11-11 brief decision that an unbounded network is reported as an invalid-input error (decided 2026-12-12 after the external review). It keeps that decision's other half: `campion_core::Status` and `Outcome` are not extended, and no finite-domain search gains an unbounded match arm. The evidence travels on the runner result path as family-owned evidence with an explicit kind, at the next run-record schema version, which the structure area owns; this task is blocked on that schema change and consumes it.

The checks already exist: `Network::check_infeasible` and `check_unbounded` (`network/check.rs:123,175`). Unboundedness needs both the feasible base flow and the cycle; a cycle alone is not enough because the network may also be infeasible. Full evidence is opt-in, like the potentials witness, so default records stay small. Migrate `benchmarks/*.py` readers of flow records in the same change.

## Boundaries

- Do not extend `campion_core::Status` or `Outcome`.
- Keep `FlowOutcome` as the library API.
- Default records carry no cut or cycle.

## Done when

- [x] An infeasible flow run records its status as infeasible and, when asked, the cut, which a test confirms with `Network::check_infeasible`.
- [x] An unbounded flow run is reported as unbounded, distinct from malformed input in the record and in the `campion flow` exit code and JSON, and when asked carries the base flow and cycle, which a test confirms with `Network::check_unbounded`.
- [x] Malformed DIMACS input still fails as a read error.
- [x] The flow brief, the runner module docs and the CLI documentation describe the new reporting.

## Validation

- cargo test -p campion-flow -p campion-cli -p campion-runner --locked
- just check

## Result

Run records gain an evidence field at schema version 5. An infeasible minimum-cost flow run records its cut, and an unbounded one its flow and negative cycle, with the payload written only under --record-evidence. An unbounded network now exits with code 5 instead of as a read error, and the bench treats it as a contradiction.

Validation:

- just check passed before the rebase; on the current main, workspace clippy, docs and 780 tests of flow, cli, runner, bench and shop scheduling passed
- Independent verifier: PASS; a separate checker confirmed every cut and cycle on 800 random networks solved by both algorithms
