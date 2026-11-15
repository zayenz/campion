+++
schema_version = 1
id = "scheduling-017"
key = "machine-oracle"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["scheduling-016"]
+++
# Add the brute-force oracle for machine scheduling

## Outcome

`campion_machine_scheduling::brute_force` finds the optimum of small non-preemptive instances by enumerating job orders, and machine assignments on parallel machines. It has an adapter and an experimental registry entry, `machine.brute_force`.

## Context

Read "Brute-force oracles" in the brief. Schedule each order semi-actively: each job starts as early as its release date, its predecessors and its machine allow. That reaches an optimum for the model's regular objectives. Preemptive instances are outside the oracle, and their tasks use certificates instead. This task adds the family's `runner` module. Follow `campion_path_search::brute_force` and its experimental registry entry, and add the module to the checked paths in `crates/campion/tests/registry.rs`. As in `pbqp-003`, the oracle honours `Limits` and refuses instances above a stated size.

## Done when

- [x] The oracle returns the optimum on hand-solved fixtures for every objective, including ones with release dates and precedences.
- [x] A preemptive instance and an instance above the size limit are refused with typed errors, and stopping on a limit never reports `Optimal`.
- [x] A property test shows that permuting the input order of the jobs leaves the optimum unchanged.
- [x] `algorithms.toml` has an experimental `machine.brute_force` entry, and the registry test passes.

## Validation

- Run `just rust`.

## Result

Added an experimental brute-force solver for small machine scheduling instances covering all seven objectives, with typed size and preemption refusals, node and time limits that never claim optimality, a runner adapter with placement certificates, hand-solved fixtures, a job-permutation proptest, and a registry entry.

Validation:

- just rust passed (fmt check, clippy -D warnings, workspace tests, rustdoc -D warnings)
- Crate tests brute_force (14) and runner (3), the registry test and crate docs pass
