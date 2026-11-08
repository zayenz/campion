+++
schema_version = 1
id = "pbqp-011"
key = "grid-generator"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
slice = "corpus"
blocked_by = []
+++
# Generate grid MRF instances

## Outcome

A seeded generator produces grid/MRF PBQP instances, and `campion-bench` manifests can name them as a generated source.

## Context

D11 in `.zdev/pbqp/brief.md` asks for grid/MRF instances. They represent the pairwise MRF track and have small pathwidth for few labels, which matters for the later beam and DP experiments (D17). Use a width × height 4-neighbour grid with L labels, random unary costs, and a choice of pairwise term: Potts, truncated linear and uniform random. Follow `uniform` in `crates/campion-pbqp/src/generators.rs` (its own SplitMix64 stream, a `to_cost` mapping) and the manifest source pattern in `crates/campion-bench/src/manifest.rs` (`Source::Uniform`, with its "To add a generator" note) and its arm in `crates/campion-bench/src/cache.rs`. The three generator tasks touch the same files, so run them one after another or expect to rebase.

## Boundaries

- Keep the generator behind the `generators` feature and independent of external random-number crates.

## Done when

- [x] The same parameters and seed give the same instance on every platform, and a fixed-seed test pins one instance per pairwise term.
- [x] Tests check the stated structure: the node and edge counts of the grid, edges only between 4-neighbours, and pairwise matrices that follow the chosen term.
- [x] A `grid` manifest source kind generates these instances through a new arm in `cache.rs`, and `benchmarks/pbqp-generated.toml` gains an entry of that kind, small enough for brute force, with a pinned sha256 and `known = { optimum = ... }` from brute force; the manifest's existing test passes.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Added a seeded grid MRF generator behind the generators feature. It builds a width × height 4-neighbour grid with L labels and random unary costs, and the pairwise term is Potts, truncated linear or uniform random. It uses its own SplitMix64 stream and a to_cost mapping. Fixed-seed tests pin one instance per pairwise term, and structure tests check node and edge counts, 4-neighbour edges and the pairwise formulas. campion-bench gains a grid manifest source and its cache arm. benchmarks/pbqp-generated.toml gains grid-4x3-1.pbqp, a 4x3 grid with 4 labels, with a pinned sha256 and a brute-force optimum of 97.

Validation:

- just check
- just msrv
- zdev check pbqp --format json
- git diff --check
- independent verification with sha256 and brute-force optimum regenerated (codex gpt-6.1-sol)
