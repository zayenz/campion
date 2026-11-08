+++
schema_version = 1
id = "pbqp-010"
key = "regalloc-generator"
area = "pbqp"
status = "open"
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

- [ ] The same parameters and seed give the same instance on every platform, and a fixed-seed test pins one instance.
- [ ] Tests check the stated structure: the graph of edges containing ∞ is chordal; every node has a finite spill option, so the instance is feasible; nodes of different register classes have different option sets; interfering nodes cannot share or alias a register; rematerialisation options cost less than spilling; and coalescing edges reward equal registers.
- [ ] A `regalloc` manifest source kind generates these instances through a new arm in `cache.rs`, and `benchmarks/pbqp-generated.toml` gains an entry of that kind, small enough for brute force, with a pinned sha256 and `known = {{ optimum = ... }}` from brute force; the manifest's existing test passes.

## Validation

- Run `just check`.
- Run `just msrv`.
