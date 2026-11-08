+++
schema_version = 1
id = "pbqp-011"
key = "grid-generator"
area = "pbqp"
status = "open"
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

- [ ] The same parameters and seed give the same instance on every platform, and a fixed-seed test pins one instance per pairwise term.
- [ ] Tests check the stated structure: the node and edge counts of the grid, edges only between 4-neighbours, and pairwise matrices that follow the chosen term.
- [ ] A `grid` manifest source kind generates these instances through a new arm in `cache.rs`, and `benchmarks/pbqp-generated.toml` gains an entry of that kind, small enough for brute force, with a pinned sha256 and `known = {{ optimum = ... }}` from brute force; the manifest's existing test passes.

## Validation

- Run `just check`.
- Run `just msrv`.
