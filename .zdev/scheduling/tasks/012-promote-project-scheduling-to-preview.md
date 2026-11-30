+++
schema_version = 1
id = "scheduling-012"
key = "promote-project"
area = "scheduling"
status = "done"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = ["scheduling-003", "scheduling-005", "scheduling-006", "scheduling-007", "scheduling-008", "scheduling-010", "scheduling-011", "scheduling-046"]
+++
# Promote the RCPSP heuristics to preview

## Outcome

Exactly these project scheduling solvers become preview algorithms, with recorded results and preview entries in `algorithms.toml`: `project.serial_sgs`, `project.parallel_sgs`, `project.multipass`, `project.forward_backward`. `project.brute_force` stays experimental. `scheduling-046` promoted `project.cpm` and `project.stn` and published the crate.

## Context

Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `path-search-006` did this. Run each of these solvers' manifests from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. The brief's "No α|β|γ dispatcher" asks `algorithms.toml` to record each algorithm's α|β|γ class. `scheduling-046` added the optional `class` key. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [x] A clean run of each of these solvers' manifests gives lines with `dirty` false and no contradiction.
- [x] `project.serial_sgs`, `project.parallel_sgs`, `project.multipass`, `project.forward_backward` each have a preview entry in `algorithms.toml` with their α|β|γ class, their modules are checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [x] `project.brute_force` keeps its experimental entry.
- [x] The documentation pages state the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check scheduling --format json`.

## Result

Promoted project.serial_sgs, project.parallel_sgs, project.multipass and project.forward_backward to preview in algorithms.toml with class PS|prec|Cmax; project.brute_force stays experimental. Each documentation page records the figures from a clean run of its manifest at aef9ea08, with hardware, time limit, reproduce command and a results table.

Validation:

- just rust passed (fmt, clippy, workspace tests including registry consistency, docs build)
- zdev check scheduling --format json returned ok
- git diff --check clean
- Independent verifier re-ran serial-sgs, parallel-sgs and multipass manifests; all figures match the doc tables
