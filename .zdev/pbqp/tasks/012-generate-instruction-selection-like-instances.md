+++
schema_version = 1
id = "pbqp-012"
key = "isel-generator"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
slice = "corpus"
blocked_by = []
+++
# Generate instruction-selection-like instances

## Outcome

A seeded generator produces instruction-selection-like PBQP instances over DAGs, and `campion-bench` manifests can name them as a generated source.

## Context

D11 in `.zdev/pbqp/brief.md` asks for instruction-selection-like DAGs. In PBQP instruction selection (Eckstein et al., Ebner et al.) each node is an IR operation, each option a pattern or instruction covering it, and an edge between producer and consumer prices or forbids (∞) combinations whose result and operand kinds do not match. Generate a random DAG, give each node options with result and operand kinds, and price kind conversions on edges. Make every instance feasible by giving each node a generic option compatible with all neighbours at a higher cost. Follow `uniform` in `crates/campion-pbqp/src/generators.rs` (its own SplitMix64 stream, a `to_cost` mapping) and the manifest source pattern in `crates/campion-bench/src/manifest.rs` (`Source::Uniform`, with its "To add a generator" note) and its arm in `crates/campion-bench/src/cache.rs`. The three generator tasks touch the same files, so run them one after another or expect to rebase.

## Boundaries

- Keep the generator behind the `generators` feature and independent of external random-number crates.

## Done when

- [x] The same parameters and seed give the same instance on every platform, and a fixed-seed test pins one instance.
- [x] Tests check the stated structure: edges follow a DAG over the generation order, incompatible kinds are forbidden, and the assignment of generic options has finite cost.
- [x] A `isel` manifest source kind generates these instances through a new arm in `cache.rs`, and `benchmarks/pbqp-generated.toml` gains an entry of that kind, small enough for brute force, with a pinned sha256 and `known = { optimum = ... }` from brute force; the manifest's existing test passes.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Added a seeded isel generator behind the generators feature. Each node is an IR operation whose operands are distinct earlier nodes, so the edges form a DAG over generation order. Option 0 is a generic pattern, compatible with every kind and costing more than any specific pattern. Edges cost 0 when kinds match or a pattern is generic, the instance's per-pair conversion cost when they differ, or ∞ when the pair cannot convert. Tests pin a fixed-seed instance and check the DAG structure, the forbidden kinds and that the all-generic assignment is finite. campion-bench gains an isel manifest source and its cache arm. benchmarks/pbqp-generated.toml gains isel-12-1.pbqp with a pinned sha256 and a brute-force optimum of 145.

Validation:

- just check
- just msrv
- zdev check pbqp --format json
- git diff --check
- independent verification with sha256 and brute-force optimum regenerated (codex gpt-6.1-sol)
