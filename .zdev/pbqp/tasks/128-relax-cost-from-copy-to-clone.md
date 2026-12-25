+++
schema_version = 1
id = "pbqp-128"
key = "clone-costs"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
blocked_by = ["pbqp-126", "pbqp-141"]
+++
# Specify run-time-width costs and relax `Cost` from `Copy` to `Clone`

## Outcome

campion-core specifies how a cost whose width is chosen at run time behaves: zero and infinity without a width, rejection of mixed widths, and how working buffers are reused so that a move allocates nothing. `Cost` then requires `Clone` instead of `Copy`, campion-pbqp's library paths work with a cost type that is only `Clone`, and i64, i128, f64 and `Lex<K>` keep their node counts, retired instructions and allocations.

## Context

Brief D2 (user, 2026-11-22) makes the cost type and its storage generic: `Lex<K>` is the fixed-width form, and a heap form, whose priority count is chosen at run time, follows by relaxing `Cost`'s `Copy` requirement without slowing i64. The order of that work was set on 2026-12-12 after the external review, keeping the feature:

1. The `Lex` trailing-range task (imported with this change) makes trailing-component overflow a typed failure. A heap form inherits the same arithmetic, so it must not inherit a silent clamp.
2. This task writes the specification and relaxes `Copy`.
3. pbqp-129 prototypes the heap form inside PBQP on a real width, measures it, and only then wires it into formats and the CLI.

The specification answers what a fixed K gets for free. `Cost::ZERO` and `Cost::INFINITY` are associated constants with no width; state what they mean for a run-time width, for example widthless values that act as the identity and the absorbing element at any width. State that instance construction rejects mixed widths with a typed error, and what an operation does if two widths ever meet. State how PBQP's working state, trail and shared incumbent store such costs: a heap clone per hot read could outweigh the feature, so prefer component storage reused across moves, with arithmetic by reference or in place. `search/incumbent.rs` already keeps i128 and `Lex` behind mutex cells, unlike the atomic cells for i64 and f64.

`Copy` is assumed across campion-core's `Cost` (crates/campion-core/src/cost.rs) and its users. In PBQP these are the instance tables, propagation, the search state, the shared incumbent, the heuristics, the checker and the formats. Other families (campion-graph, campion-path-search, campion-flow and others) also use `Cost`; they keep `Copy` by stating it explicitly in their own bounds. Hot paths may need arithmetic by reference, or a split between a `Copy` fast path and a cloning path.

## Boundaries

- Other families keep explicit `Copy` bounds on their own generic code; they are not migrated.
- i64, i128, f64 and `Lex<K>` keep their node counts and their speed within noise.
- No heap cost type is added here; pbqp-129 adds it.
- The bindings are unchanged.

## Done when

- [x] campion-core's `Cost` docs specify, for a run-time-width cost, the meaning of `ZERO` and `INFINITY` without a width, the typed rejection of mixed widths at instance construction, and how PBQP's working state, trail and incumbent reuse component storage so that a move allocates nothing.
- [x] `Cost` requires `Clone`; generic code in other crates that relies on `Copy` states `Copy` explicitly, and the docs say how hot paths avoid clones for `Copy` types and which crates still require `Copy`.
- [x] A test-only cost type that is `Clone` but not `Copy` solves generated PBQP instances through the exact solvers, heuristics and checker, and agrees with i64 in status and cost.
- [x] benchmarks/pbqp-gap.toml and the lexicographic pbqp-layout entries give identical node counts for deterministic runs that finish before the limit; unfinished searches are compared under the same node budget. Retired instructions and allocation counts on fixed i64 and `Lex<K>` cases are recorded before and after on equal work, and i64 stays within noise.

## Validation

- Run `just check`.
- Run `just bench` on benchmarks/pbqp-gap.toml and the lexicographic pbqp-layout entries from a clean checkout, one run at a time, as the brief's load rule allows.

## Result

Cost requires Clone instead of Copy, so a cost can own heap storage. The Cost docs and ADR 0012 specify widthless zero and infinity, the typed rejection of mixed widths at construction, the panic when two widths meet later, and in-place reuse of cost storage by moves, undo, trail and incumbent. Code that needs Copy states it. A test-only heap cost runs the PBQP solvers and checker. Results, node counts and allocation counts are unchanged; retired instructions change by -0.3% to +1.1% on i64 under a node budget (+1.4% in one full CELAR6-SUB1 run), -2.4% to -3.2% on Lex and +0.2% to +0.4% on i128.

Validation:

- just rust, just python and just cpp: exit 0 (315 Rust test binaries, 929 Python tests, 19/19 ctests; generated headers unchanged)
- Instruction, node and allocation counts recomputed independently from the raw logs in campion-evidence/campion/pbqp-128
- Each regression test for widthless costs fails without its fix
