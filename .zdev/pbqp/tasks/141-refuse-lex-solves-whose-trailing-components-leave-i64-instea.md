+++
schema_version = 1
id = "pbqp-141"
key = "lex-trailing-range"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = []
+++
# Refuse `Lex` solves whose trailing components leave i64 instead of clamping them

## Outcome

A trailing component of `Lex<K>` that leaves i64 never saturates silently. In release builds the narrowing fails at once, and a PBQP solve on `Lex<K>` returns a typed range error at a checked move boundary before the value can reach pruning, a bound, an incumbent or a proof. ADR 0012 states that algorithms whose correctness rests on scalar magnitude bounds accept only scalar costs or check each component.

## Context

`Lex<K>` (crates/campion-core/src/cost/lex.rs) adds component by component in i128 and narrows back to i64. The leading component follows the scalar rule. A trailing component that leaves i64 fails a `debug_assert!` in `narrow_trailing` (around line 143) and saturates to i64::MIN or i64::MAX in release builds, which silently changes the value. The type's docs (around lines 42–62) call the factor of 2¹⁵ between the builder's per-component limit and i64::MAX an engineering margin, not a proof: the leading component of every working cost stays between zero and the instance's worst total under cost moves, because the leading component of a lexicographic minimum is the minimum of the leading components, but trailing components have no such bound. `campion-pbqp`'s builder enforces the per-component rule (`check_components` in crates/campion-pbqp/src/builder.rs, around lines 190–225, M_k ≤ 2⁴⁷ per component, `BuildError::ComponentRange`). No PBQP overflow on an accepted instance has been demonstrated, but a clamped trailing value can change a comparison and so a prune, and a post-solve recomputation by the checker catches a wrong incumbent cost, not a better solution that a wrong bound pruned.

The external review of 2026-12-12 showed the same clamp giving a wrong answer in path search: with m = 2⁶² + 1, `Lex<2>` edges 0→1 (0, m), 1→2 (0, m), 2→3 (1, −m), 0→3 (1, m − 1) and 3→0 (2, 0), Dijkstra's range check doubles the largest weight (2, 0) and accepts, the chain's trailing sum 2m exceeds i64::MAX by 3, and in release the clamped chain reaches node 3 at (1, m − 3) and beats the correct direct edge. The path-search area fixes that algorithm in its own task; this task fixes the shared arithmetic contract and PBQP, and documents the scalar-only assumption for every family.

Work in two steps (decided 2026-12-12 after the external review):

1. Containment: make the release narrowing fail at once with a clear message instead of clamping. A release panic is temporary; it only turns a silent wrong value into a visible failure.
2. A typed refusal in PBQP: detect a trailing result that would leave i64 at checked move boundaries of the working state (the EPT kernel and unary projection under `crates/campion-pbqp/src/working/`, and the `minus_sum` callers) and end the solve with a documented typed error before the value reaches pruning, a bound, an incumbent or a proof, so that the panic is unreachable from a PBQP solve. One way is a checked operation on `Cost` whose scalar implementations are the plain operation, so i64, i128 and f64 keep their code and speed. The alternative is a proved bound on the allowed move sequence that the builder enforces, written down in the docs. Keep fold-order errors (`ProofError::FoldReach`, crates/campion-pbqp/src/proof.rs around lines 763–811) distinct from arithmetic overflow.

The LAP clique slot (`search/clique_slot.rs`) calls `campion_graph::assignment`'s dense workspace, whose `fits_range` (crates/campion-graph/src/assignment.rs, around lines 706–747) doubles the lexicographically largest magnitude; that bounds scalar costs only. Check whether `Config::lap` runs on `Lex<K>`; if it does, refuse it there with a typed error or show that each component stays in range. The graph area owns assignment.rs's generic API; if a graph task changes `fits_range` for vector costs, build on it rather than duplicating it.

Move the table-specific range derivation (the M_k rule and the arithmetic giving 2⁴⁸ per normalised sum) from lex.rs's docs to beside the builder's `check_components`. Keep in campion-core only the operation contract: exact component-wise arithmetic, the leading-component infinity rule and the failure semantics for trailing overflow.

ADR 0012 (docs/adr/0012-generic-costs-exact-integers-first.md) says core's `Cost` has "defined overflow behaviour" but not that vector costs carry no magnitude bound on trailing components. Add the scalar-only range assumption: an algorithm whose correctness argument rests on scalar magnitudes (doubling the largest weight, summing absolute maxima) accepts only scalar costs, for example by refusing a cost whose `components()` is `Some`, or checks each component.

pbqp-128 and pbqp-129 (run-time-width costs, brief D2) wait for this task, so that the heap form does not inherit a silent clamp.

## Boundaries

- i64, i128 and f64 keep their code paths, node counts and speed.
- Path search, assignment and other families change only through the shared `Lex` failure semantics; their own refusals belong to their areas' tasks.
- No change to the builder's per-component limit unless the proof of a move bound needs it.
- Proof logging and the fold rules of pbqp-127 are unchanged.

## Done when

- [x] `narrow_trailing` no longer saturates: in release builds a trailing component outside i64 fails at once with a message naming the component, and the `Lex` docs state this failure semantics.
- [x] A PBQP solve on `Lex<K>` that would produce a trailing component outside i64 returns a documented typed error before the value affects pruning, a bound, an incumbent or a proof, or the docs prove a bound on the move sequence that the builder enforces.
- [x] A property test applies random sequences of projections, extensions and undo with signed trailing priorities to the working state on `Lex<K>` and compares every reparametrised cost and c₀ with a widened oracle that computes each component in i128; a focused test drives a move sequence past the margin and gets the typed error; both run in debug and in release builds.
- [x] The LAP clique slot on `Lex<K>` is refused with a typed error or documented as range-safe per component, with a test.
- [x] The table-specific range derivation lives beside the builder's `check_components`, and lex.rs keeps the operation contract and failure semantics.
- [x] ADR 0012 records the scalar-only range assumption and how algorithms refuse or check vector costs.
- [x] benchmarks/pbqp-gap.toml and the lexicographic pbqp-layout entries give identical node counts for deterministic runs that finish before the limit.

## Validation

- Run `just check`.
- Run the new tests with `cargo test --release -p campion-core -p campion-pbqp`.
- Compare node counts on benchmarks/pbqp-gap.toml and the lexicographic pbqp-layout entries before and after, one run at a time.

## Result

Lex trailing components no longer clamp: narrow_trailing panics in every build, and PBQP solves on Lex return SolveError::ComponentRange instead of letting an out-of-range value reach pruning, a bound, an incumbent or a proof. The working graph keeps trailing components within W = 2^59 (largest fixed-size sum 11W < 2^63); a move past W records a sticky RangeFault and changes nothing, the engine stops and the search stops every worker. DEE and bucket elimination guard their unbounded sums; substitution declines on a fault. LAP on Lex is refused with CliqueBoundNeedsScalarCosts. Public Lex::COMPONENT_LIMIT removed; the M_k derivation moved to the builder; ADR 0012 states the scalar-only range rule. Node counts unchanged on all finished pbqp-gap and pbqp-layout-lex runs.

Validation:

- Independent verifier PASS after one rework round: cargo test --release -p campion-core -p campion-pbqp (end-to-end ComponentRange tests across exact strategies, solve_shared and LNS repair; kernel Lex<3> property test), debug run of the range tests, workspace clippy -D warnings, fmt, campion-ffi build, git diff --check; node counts rerun at ee32585 match before/after. Implementer just check passed (C++ after reconfiguring CMake to the current SDK). Landed on 6b7a5ed, whose only change since the verified base is the disjoint scheduling-056 crate.
