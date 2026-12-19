+++
schema_version = 1
id = "structure-031"
key = "registry-configurations"
area = "structure"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Let PBQP's runner tell its algorithms from its configurations

## Outcome

`campion-pbqp`'s runner exports the ids that need a registry entry separately from the ids that only name a configuration of a registered algorithm, and the registry test reads that split instead of subtracting a central PBQP list. ADRs 0006 and 0014 say when a change needs a new solver id and when a standalone library result gets a runner adapter.

## Context

`crates/campion/tests/registry.rs` (lines 28–71) keeps `PBQP_CONFIGURATION_IDS`, 20 PBQP runner ids such as `pbqp.dfs_bab_wdeg_edac_rii`, `pbqp.hbfs_edac` and `pbqp.portfolio`, and filters them out of `campion_pbqp::runner::SOLVER_IDS` before checking that every id has an entry in `algorithms.toml`. Every new PBQP ablation therefore edits the facade's test. Move the distinction to PBQP: its runner exports the algorithm ids that need maturity and, separately, the configuration (ablation) ids, each kept next to the configuration it names in `crates/campion-pbqp/src/runner.rs`. Keep the compile-checked `checked_modules!` list and the registry test's rules otherwise unchanged.

Rule to record, decided 2026-12-12 after the external review: a new search with different guarantees (for example a future DDS) gets its own experimental id when it lands; a changed knob on the same algorithm is a configuration. A standalone library result such as girth (`campion-path-search/src/girth.rs`) or closure gets a runner adapter, and with it a registry entry, only when a command and a benchmark would be useful; without one it is still an algorithm, not an inert data structure. ADR 0014 currently says only that "building blocks that solve no problem of their own, such as union-find, need no entry", and ADR 0006 says nothing about configurations.

`pbqp-106` reworks how exact configurations are named and parsed; keep the existing ids unchanged so the two tasks do not collide.

## Boundaries

- Keep every existing solver and configuration id, and every `algorithms.toml` entry, unchanged.
- Do not reclassify graph helpers as missing solvers.

## Done when

- [x] `crates/campion/tests/registry.rs` has no list of PBQP ids; it takes PBQP's algorithm ids from `campion-pbqp`'s runner, and a PBQP configuration id without an entry still passes while an algorithm id without one fails.
- [x] The configuration ids live in `crates/campion-pbqp/src/runner.rs` beside the configurations they name.
- [x] ADR 0006 states the solver-versus-configuration rule, and ADR 0014 states when a standalone library result gets a runner adapter and registry entry.

## Validation

- `cargo test -p campion --locked`
- `just rust`

## Result

Code split was already on main (SOLVER_IDS and CONFIGURATION_IDS in campion-pbqp runner.rs with a classification test; the registry test reads only SOLVER_IDS). Amended ADR 0006 with the solver-versus-configuration rule and ADR 0014 with when a standalone library result gets a runner adapter and registry entry.

Validation:

- Worktree verifier: git diff --check clean; cargo test -p campion and campion-pbqp runner tests pass; ADR claims checked against code; identical staged diff on main.
