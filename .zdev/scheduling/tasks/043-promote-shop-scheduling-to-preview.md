+++
schema_version = 1
id = "scheduling-043"
key = "promote-shop"
area = "scheduling"
status = "done"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = ["scheduling-032", "scheduling-035", "scheduling-036", "scheduling-037"]
+++
# Promote the flow-shop solvers to preview

## Outcome

`shop.johnson` and `shop.neh` become preview algorithms, with recorded results and preview entries in `algorithms.toml`, and `campion-shop-scheduling` enters the facade's default features. `shop.brute_force` stays experimental. The job-shop solvers are promoted later by scheduling-057.

## Context

The first shop milestone is `scheduling-031` to `scheduling-037`: model and checker, evaluator, formats, oracle, Johnson's rule, NEH with Taillard's acceleration and the regenerated Taillard instances (brief, "Order of promotion"). Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `path-search-006` and `scheduling-046` did this. Run `benchmarks/shop-johnson.toml`, `benchmarks/shop-neh.toml` and `benchmarks/shop-neh-taillard.toml` from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. The optional `class` key already exists in `algorithms.toml`; record `F2||Cmax` for Johnson's rule and `F|prmu|Cmax` for NEH. Promoting the crate's first algorithms removes `publish = false` under ADR 0006; that is a gate change in the checkout, not a release. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [x] A clean run of the three manifests gives lines with `dirty` false and no contradiction.
- [x] `shop.johnson` and `shop.neh` have preview entries in `algorithms.toml` with their class, their modules are checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [x] `shop.brute_force` keeps its experimental entry.
- [x] `campion-shop-scheduling` is enabled in the facade's default features, `publish = false` is gone from its `Cargo.toml`, the crate table in `docs/architecture.md` marks it publishable, and the Johnson and NEH pages state the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check scheduling --format json`.

## Result

Johnson's rule and NEH are preview solvers with measured pages; the crate is publishable and in the facade's defaults.

Validation:

- cargo clippy, cargo doc and 284 tests passed for the shop crate, facade, CLI and bench
- Independent verifier: PASS after one focused recheck
