+++
schema_version = 1
id = "pbqp-128"
key = "clone-costs"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
blocked_by = ["pbqp-126"]
+++
# Relax `Cost` from `Copy` to `Clone`

## Outcome

`campion_core::Cost` requires `Clone` instead of `Copy`, and campion-pbqp's library paths work with a cost type that is only `Clone`. i64, i128, f64 and `Lex<K>` keep their behaviour and speed.

## Context

Brief D2 (user, 2026-11-22) makes the cost type and its storage generic: `Lex<K>` is the fixed-width form, and a heap form, whose priority count is chosen at run time, follows by relaxing `Cost`'s `Copy` requirement without slowing i64. The heap-lexicographic-costs task adds that form on top of this migration.

`Copy` is assumed across campion-core's `Cost` (crates/campion-core/src/cost.rs) and its users. In PBQP these are the instance tables, propagation, the search state, the shared incumbent (search/incumbent.rs), the heuristics, the checker and the formats. Other families (campion-graph, campion-path-search, campion-flow and others) also use `Cost`. Hot paths may need arithmetic by reference, or a split between a `Copy` fast path and a cloning path.

## Boundaries

- Other families may keep explicit `Copy` bounds on their own generic code; they are not migrated.
- i64, i128, f64 and `Lex<K>` keep their node counts and their speed within noise.
- The bindings are unchanged.

## Done when

- [ ] `Cost` requires `Clone`, and its docs say how hot paths avoid clones for `Copy` types and which crates still require `Copy`.
- [ ] A test-only cost type that is `Clone` but not `Copy` solves generated PBQP instances through the exact solvers, heuristics and checker, and agrees with i64 in status and cost.
- [ ] benchmarks/pbqp-gap.toml gives identical node counts for deterministic runs that finish before the limit. Unfinished searches are compared under the same node budget, not by nodes accumulated in a timed run, and timing is measured separately on equal work. The lexicographic pbqp-layout entries are compared the same way.

## Validation

- Run `just check`.
- Run `just bench` on benchmarks/pbqp-gap.toml and the lexicographic pbqp-layout entries from a clean checkout, one run at a time, as the brief's load rule allows.
