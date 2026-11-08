+++
schema_version = 1
id = "pbqp-010"
key = "regalloc-generator"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "high"
slice = "corpus"
blocked_by = []
+++
# Generate register-allocation-like instances

## Outcome

A seeded generator produces register-allocation-like PBQP instances, and `campion-bench` manifests can name them as a generated source.

## Context

D11 in `.zdev/pbqp/brief.md` lists the structure: chordal interference, register classes, aliasing, spill and rematerialisation options, and coalescing. The S1 exit criterion measures heuristics on these instances, and open question 15 (flat-cost colouring) makes them the main stress test for S2. Follow LLVM's shape described in [the reference implementations](../background/reference-implementations.md): option 0 spills at the node's spill cost, the other options are registers of the node's class (and, for some nodes, a rematerialisation option at a cost below spilling), interference edges forbid the same or aliasing registers with ∞, and coalescing edges give a negative cost to equal registers. Live ranges as intervals give chordal interference. Follow `uniform` in `crates/campion-pbqp/src/generators.rs` (its own SplitMix64 stream, a `to_cost` mapping) and the manifest source pattern in `crates/campion-bench/src/manifest.rs` (`Source::Uniform`, with its "To add a generator" note) and its arm in `crates/campion-bench/src/cache.rs`. The three generator tasks touch the same files, so run them one after another or expect to rebase.

## Boundaries

- Keep the generator behind the `generators` feature and independent of external random-number crates.

## Done when

- [x] The same parameters and seed give the same instance on every platform, and a fixed-seed test pins one instance.
- [x] Tests check the stated structure: the graph of edges containing ∞ is chordal; every node has a finite spill option, so the instance is feasible; nodes of different register classes have different option sets; interfering nodes cannot share or alias a register; rematerialisation options cost less than spilling; and coalescing edges reward equal registers.
- [x] A `regalloc` manifest source kind generates these instances through a new arm in `cache.rs`, and `benchmarks/pbqp-generated.toml` gains an entry of that kind, small enough for brute force, with a pinned sha256 and `known = { optimum = ... }` from brute force; the manifest's existing test passes.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Added a seeded regalloc generator (interval live ranges, double and single register classes with aliasing, spill as option 0, cheaper remat options, ∞ interference on shared or aliasing registers, negative coalescing on equal registers), a regalloc manifest source with its cache.rs arm, and a 10-node entry in benchmarks/pbqp-generated.toml with known optimum 2.

Validation:

- just check passed
- just msrv passed
- campion-bench regenerated sha256 09ab8521… and brute force proved optimum 2
- independent verification (Codex gpt-6.1-sol, full review) passed; snapshot W657c8da8afadbd98 equal
