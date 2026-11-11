+++
schema_version = 1
id = "scheduling-012"
key = "promote-project"
area = "scheduling"
status = "open"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = ["scheduling-003", "scheduling-005", "scheduling-006", "scheduling-007", "scheduling-008", "scheduling-010", "scheduling-011"]
+++
# Promote project scheduling to preview

## Outcome

Exactly these project scheduling solvers become preview algorithms, with recorded results and preview entries in `algorithms.toml`: `project.cpm`, `project.stn`, `project.serial_sgs`, `project.parallel_sgs`, `project.multipass`, `project.forward_backward`. `project.brute_force` stays experimental.

## Context

Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `path-search-006` did this. Run each of the family's manifests from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. The brief's "No α|β|γ dispatcher" asks `algorithms.toml` to record each algorithm's α|β|γ class. If no scheduling family has done so yet, add an optional `class` key, documented in the file's header and read by `crates/campion/tests/registry.rs`. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [ ] A clean run of every project scheduling manifest gives lines with `dirty` false and no contradiction.
- [ ] `project.cpm`, `project.stn`, `project.serial_sgs`, `project.parallel_sgs`, `project.multipass`, `project.forward_backward` each have a preview entry in `algorithms.toml` with their α|β|γ class, their modules are checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [ ] `project.brute_force` keeps its experimental entry.
- [ ] `campion-project-scheduling` is enabled in the facade's default features, `publish = false` is gone from its `Cargo.toml`, and the documentation pages state the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check scheduling --format json`.
