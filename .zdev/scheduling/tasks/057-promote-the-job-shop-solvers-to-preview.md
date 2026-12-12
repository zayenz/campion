+++
schema_version = 1
id = "scheduling-057"
key = "promote-job-shop"
area = "scheduling"
status = "open"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = ["scheduling-038", "scheduling-039", "scheduling-040", "scheduling-041", "scheduling-042", "scheduling-043"]
+++
# Promote the job-shop solvers to preview

## Outcome

`shop.giffler_thompson`, `shop.tabu_search` and `shop.shifting_bottleneck` become preview algorithms, with recorded results and preview entries in `algorithms.toml`.

## Context

This is the second shop milestone (brief, "Order of promotion"); `scheduling-043` already promoted Johnson's rule and NEH and published the crate. Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `scheduling-043` did this. Run the generated and public manifests of the three solvers (`benchmarks/shop-giffler-thompson.toml`, `shop-tabu-search*.toml`, `shop-shifting-bottleneck*.toml`) from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. Record the class `J||Cmax` for each. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [ ] A clean run of every manifest of the three solvers gives lines with `dirty` false and no contradiction.
- [ ] `shop.giffler_thompson`, `shop.tabu_search` and `shop.shifting_bottleneck` have preview entries in `algorithms.toml` with their class, their modules are checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [ ] `shop.brute_force` keeps its experimental entry, and the three pages state the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check scheduling --format json`.
