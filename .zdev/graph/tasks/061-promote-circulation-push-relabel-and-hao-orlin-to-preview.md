+++
schema_version = 1
id = "graph-061"
key = "promote-flow-extensions"
area = "graph"
status = "done"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = ["graph-057", "graph-059", "graph-060"]
+++
# Promote circulation, push-relabel and Hao-Orlin to preview

## Outcome

Feasible circulation, push-relabel and Hao-Orlin are preview algorithms: their results are recorded and `algorithms.toml` says so.

## Context

Stage G11 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `graph-026` did this. Run each manifest from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [x] A clean run of the circulation, push-relabel and Hao-Orlin manifests gives lines with `dirty` false and no contradiction.
- [x] Each solver has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [x] The documentation pages state the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check graph`.

## Result

Promoted feasible circulation, push-relabel and Hao-Orlin to preview in algorithms.toml and recorded clean-run figures at efe2ecd0 on their documentation pages.

Validation:

- Clean-checkout runs of the circulation, push-relabel and Hao-Orlin manifests at efe2ecd gave 9 records with dirty false, no contradiction, status optimal, costs matching the documented tables
- the_registry_agrees_with_the_code passed; flow, cut and circulation modules are checked in crates/campion/tests/registry.rs
- just rust: cargo fmt --check and workspace clippy -D warnings passed; 72 workspace test binaries passed before a harness time limit (diff touches no Rust code)
- zdev check graph passed; git diff --check clean
