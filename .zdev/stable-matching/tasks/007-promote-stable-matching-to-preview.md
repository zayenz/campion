+++
schema_version = 1
id = "stable-matching-007"
key = "promote-stable"
area = "stable-matching"
status = "done"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = ["stable-matching-006", "stable-matching-011"]
+++
# Promote optimal stable matching to preview

## Outcome

Optimal stable matching is a preview algorithm: its results are recorded and `algorithms.toml` says so. `stable-matching-011` promoted Gale-Shapley and stable roommates and published the crate.

## Context

Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `path-search-006` did this. Run the manifest from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [x] A clean run of `benchmarks/stable-matching-optimal.toml` gives lines with `dirty` false and no contradiction.
- [x] `stable.optimal` has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [x] Its documentation page states the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check stable-matching`.

## Result

Promoted the optimal stable matching solver to preview: added the stable.optimal registry entry citing Irving, Leather and Gusfield (1987) and Picard (1976), added the module to the registry test list, and updated the documentation page with benchmark figures, commit, hardware and the reproduction command.

Validation:

- just rust passed; zdev check stable-matching passed; benchmarks/stable-matching-optimal.toml run in a fresh clone at HEAD reached the known optima 21, 10293 and 46743 with times close to the documented figures.
