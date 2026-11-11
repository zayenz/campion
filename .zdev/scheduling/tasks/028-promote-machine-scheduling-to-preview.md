+++
schema_version = 1
id = "scheduling-028"
key = "promote-machine"
area = "scheduling"
status = "open"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = ["scheduling-018", "scheduling-019", "scheduling-020", "scheduling-021", "scheduling-022", "scheduling-023", "scheduling-024", "scheduling-025", "scheduling-026", "scheduling-027"]
+++
# Promote machine scheduling to preview

## Outcome

Exactly these machine scheduling solvers become preview algorithms, with recorded results and preview entries in `algorithms.toml`: `machine.smith`, `machine.edd`, `machine.moore_hodgson`, `machine.lawler_moore`, `machine.lawler`, `machine.mcnaughton`, `machine.list`, `machine.lpt`, `machine.spt`, `machine.assignment`, `machine.activity_selection`, `machine.weighted_intervals`, `machine.interval_partitioning`, `machine.jps`, `machine.carlier`, `machine.subset_dp`. `machine.brute_force` stays experimental.

## Context

Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `path-search-006` did this. Run each of the family's manifests from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. The brief's "No α|β|γ dispatcher" asks `algorithms.toml` to record each algorithm's α|β|γ class. If no scheduling family has done so yet, add an optional `class` key, documented in the file's header and read by `crates/campion/tests/registry.rs`. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [ ] A clean run of every machine scheduling manifest gives lines with `dirty` false and no contradiction.
- [ ] `machine.smith`, `machine.edd`, `machine.moore_hodgson`, `machine.lawler_moore`, `machine.lawler`, `machine.mcnaughton`, `machine.list`, `machine.lpt`, `machine.spt`, `machine.assignment`, `machine.activity_selection`, `machine.weighted_intervals`, `machine.interval_partitioning`, `machine.jps`, `machine.carlier`, `machine.subset_dp` each have a preview entry in `algorithms.toml` with their α|β|γ class, their modules are checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [ ] `machine.brute_force` keeps its experimental entry.
- [ ] `campion-machine-scheduling` is enabled in the facade's default features, `publish = false` is gone from its `Cargo.toml`, and the documentation pages state the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check scheduling --format json`.
