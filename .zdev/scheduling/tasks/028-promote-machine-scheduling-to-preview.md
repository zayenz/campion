+++
schema_version = 1
id = "scheduling-028"
key = "promote-machine"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["scheduling-018", "scheduling-019", "scheduling-020", "scheduling-021", "scheduling-022", "scheduling-023", "scheduling-024", "scheduling-025", "scheduling-026", "scheduling-050"]
+++
# Promote machine scheduling to preview by completed group

## Outcome

The completed machine scheduling solvers become preview algorithms, one whole group at a time, with recorded results and preview entries in `algorithms.toml`. The single-machine and unary group is promoted at least; the parallel-machine and fixed-interval groups are promoted in the same task when their checks and clean runs pass. `machine.brute_force` stays experimental, and `machine.subset_dp` (`scheduling-027`) is not part of this task.

## Context

All fifteen non-oracle `machine.*` solvers are done, each with a runner adapter, a manifest `benchmarks/machine-*.toml` and a `campion machine` command, and each has an experimental entry in `algorithms.toml`. Having a manifest does not by itself meet the preview gate. The groups are:

- single machine and unary: `machine.smith`, `machine.edd`, `machine.moore_hodgson`, `machine.lawler_moore`, `machine.lawler`, `machine.jps`, `machine.carlier`;
- parallel machines: `machine.mcnaughton`, `machine.list`, `machine.lpt`, `machine.spt`, `machine.assignment`;
- fixed intervals: `machine.activity_selection`, `machine.weighted_intervals`, `machine.interval_partitioning`.

Read "Benchmarking" and "Maturity" in `docs/architecture.md` (preview needs property and cross-check tests, recorded results on the family's benchmark set, a page in `docs/algorithms/` and the CLI), and see how `path-search-006` and `scheduling-046` did this. Run each manifest of a group from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. A schedule that passes the checker proves feasibility only; an expected optimum on a large generated instance that came from the solver itself is regression evidence, not proof, so pages say which figures the oracle or a bound confirms.

The optional `class` key already exists in `algorithms.toml` (header comment) and is read by `crates/campion/tests/registry.rs`; the `project.*` entries use it. Fill it for each promoted solver whose problem has an α|β|γ class, such as `1||ΣwjCj` for Smith's rule or `1|rj|Lmax` for Carlier. Leave it out for the fixed-interval solvers and describe their problem in plain words on the page, as the brief decides. The solver modules are already in the checked paths of `crates/campion/tests/registry.rs`.

Promoting the first group gives the crate its first preview algorithm, so under ADR 0006 the crate enters the facade's default features and loses `publish = false`, as `scheduling-046` did for project scheduling. That is a gate change in the checkout, not a release. If a group misses a gate, fix a small gap in this task; otherwise leave that group experimental, name the failing gate in the Result, and do not lower the gate.

## Boundaries

- Do not add solvers, bindings or `machine.subset_dp`.

## Done when

- [x] A clean run of every manifest of each promoted group gives lines with `dirty` false and no contradiction.
- [x] Every solver of the single-machine and unary group has a preview entry in `algorithms.toml` with its class, and the consistency test passes.
- [x] Each of the parallel-machine and fixed-interval groups is either promoted as a whole, with classes for the parallel-machine solvers and none for the fixed-interval solvers, or left experimental with its failing gate named in the Result.
- [x] `machine.brute_force` keeps its experimental entry.
- [x] `campion-machine-scheduling` is enabled in the facade's default features, `publish = false` and its comment are gone from its `Cargo.toml`, the crate table in `docs/architecture.md` marks it publishable, and the pages of the promoted solvers state the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check scheduling --format json`.

## Result

Promoted the single-machine and unary, parallel-machine and fixed-interval groups to preview with alpha|beta|gamma classes; brute_force and subset_dp stay experimental. machine-scheduling is now a facade default feature and publishable. The pages record 15 clean manifest runs at eaf96ec and separate proven optima (McNaughton bound, certificates, preemptive bound for Carlier) from regression evidence.

Validation:

- Independent verifier PASS (after one wording fix): cargo test -p campion --test registry (8), cargo test -p campion-machine-scheduling, cargo test -p campion --doc (11), git diff --check; implementer just rust passed; page figures match the run records.
