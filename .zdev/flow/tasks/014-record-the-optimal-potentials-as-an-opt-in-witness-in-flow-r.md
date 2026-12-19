+++
schema_version = 1
id = "flow-014"
key = "potentials-witness"
area = "flow"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Record the optimal potentials as an opt-in witness in flow run records

## Outcome

With `record_potentials = "true"` in the solver configuration, an optimal SSP or network simplex run record carries the node potentials as its witness, and a reader can confirm the optimum from the record with `Network::check_optimal`.

## Context

The flow runner adapters (`crates/campion-flow/src/runner.rs`, `recorded_outcome` at ~247-258) set `type Witness = ()` and drop `OptimalFlow::potentials`, the certificate that proves optimality. Run record schema 2 already has a `witness` field for the evidence of `bound` (`crates/campion-runner/src/record.rs:73-80`), and for a proven optimum the bound is the cost, so potentials fit that field without a schema change.

Follow the PBQP exact adapters' opt-in: they record their root certificate only when the solver configuration has `record_certificate = "true"` (`crates/campion-pbqp/src/runner.rs:24-40`). Potentials are one i64 per node, so keep them out of default records (decided 2026-12-12 after the external review). Use `Option<Vec<i64>>` as the witness type, `None` unless asked for. `FlowOutcome` stays the library API.

The Hoffman cut and the unbounded cycle need a record schema change; the separate flow task for typed record evidence carries them.

## Boundaries

- Do not change the default record of any flow solver.
- Do not change `campion_core::Outcome` or the runner schema.

## Done when

- [x] SSP and network simplex adapters accept `record_potentials = "true"` and then record the potentials of an optimal run as the witness, in node order.
- [x] A test reads a record's flows and potentials back and confirms them with `Network::check_optimal`.
- [x] Without the option, records are unchanged, and the runner module docs and the flow documentation pages describe the option.

## Validation

- cargo test -p campion-flow -p campion-cli --locked
- just rust

## Result

The Ssp and NetworkSimplex runner adapters gain record_potentials(bool) (mirroring PBQP record_certificate) with Witness = Option<Vec<i64>>: an optimal run with the option records OptimalFlow::potentials in node order and the solver configuration gets record_potentials = "true"; default records are unchanged. campion flow min-cost gains --record-potentials. A test rebuilds OptimalFlow from the record alone and confirms it with Network::check_optimal for both solvers; docs describe the option. Runner schema and campion_core::Outcome unchanged; adapters are now built with ::default().

Validation:

- just rust passed in the worktree rebased on main (including a coordinator fix to flow-013's runner test for the non-unit adapters); verifier compared default CLI records between main and the branch (identical apart from elapsed time); independent verifier pass
