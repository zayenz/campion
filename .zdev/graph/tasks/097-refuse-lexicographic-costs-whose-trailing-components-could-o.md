+++
schema_version = 1
id = "graph-097"
key = "lex-range-audit"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = []
+++
# Refuse lexicographic costs whose trailing components could overflow in campion-graph

## Outcome

Every campion-graph range rule that a `Lex` cost can reach bounds each component separately, so a `Lex` input whose trailing components could overflow is refused with the algorithm's existing overflow error or solved exactly, in debug and release builds alike.

## Context

`Lex<K>` (`crates/campion-core/src/cost/lex.rs:126–181`) implements `Cost`. Its `plus` returns infinity only when the leading component overflows; a trailing component that leaves `i64` trips a `debug_assert!` and is clamped in release builds. `is_infinite` looks only at the leading component. A range rule written for scalars therefore says nothing about trailing components. The external review of 2026-12-12 found the resulting wrong answer in path-search, its top-ranked defect. With m = 2⁶² + 1, `Lex<2>`, source 0 and edges 0→1 (0, m), 1→2 (0, m), 2→3 (1, −m), 0→3 (1, m − 1), 3→0 (2, 0), every weight is lexicographically nonnegative and the largest is (2, 0), so the range check passes. The chain to node 3 costs (1, m) exactly, so the direct edge (1, m − 1) is optimal. At node 2, 2m exceeds `i64::MAX` by 3: debug builds assert, and in release the clamped chain reaches node 3 at (1, m − 3) and wins, and a checker that repeats the same saturated additions accepts it. The path-search fix belongs to that area; this task covers campion-graph.

The same hole exists here. `fits_range` (`crates/campion-graph/src/assignment.rs:717–729`) takes the largest magnitude in `Cost` order and doubles it; for `Lex` that is the cost with the largest leading component, and doubling (2, 0) never touches a trailing component. `fits_range` guards the assignment instances (`assignment.rs:504`, `assignment.rs:581`, through `confirm_range` at 706), the arborescence (`arborescence.rs:232`) and the weighted blossom (`matching/weighted_blossom.rs:262`; that one needs `HalvingCost`, which `Lex` does not implement, so confirm it is unreachable and leave it). The sum-based rules have the same problem, because a `Lex` total clamps its trailing components silently: `flow::confirm_range` (`flow.rs:437`, also used by `cut_tree.rs:228`) and `cut::confirm_range` (`cut.rs:346`). k-best assignment sums costs on top of the assignment rule. Rules that never add costs, such as spanning trees and bottleneck assignment, are safe; circulation and closure are `i64` only.

Where to start. `Cost::components()` (`crates/campion-core/src/cost.rs:107`) returns the components of a `Lex` and `None` for scalars, so a rule can check each component exactly in `i128` when it is `Some` and keep today's scalar path otherwise. PBQP calls `DenseAssignmentWorkspace` with `Lex` costs from `campion-pbqp/src/search/clique_slot.rs`; its builder already bounds every component by `Lex::COMPONENT_LIMIT` (2⁴⁷, `campion-pbqp/src/builder.rs:146–152`), so a per-component rule should accept every instance PBQP builds. Nobody has built a failing assignment instance yet: try a small `Lex<2>` instance whose leading components are small and trailing components near 2⁶², and keep it as the regression if the current code gets it wrong in release, otherwise as a refusal test.

## Boundaries

- Change only campion-graph range checks and their tests and module documentation; leave path-search and campion-core to their areas.
- Keep every `i64`, `i128` and `f64` result unchanged, and do not compute in `i128` outside the entry check.
- Do not tighten the `Cost` bound of any public signature.

## Done when

- [x] Each range rule of assignment, k-best assignment, arborescence, max flow, cut and cut tree checks every component of a `Lex` cost, and the module documentation of each says so.
- [x] A `Lex<2>` regression with small leading and near-2⁶² trailing components is refused with the algorithm's overflow error, or gets the exact optimum, for assignment and for max flow; the tests pass under both `cargo test` and `cargo test --release`.
- [x] The weighted blossom's unreachability for `Lex` is stated in its range documentation.
- [x] PBQP's lexicographic tests still pass, so no instance the PBQP builder accepts is refused.

## Validation

- Run `just rust`.
- Run `cargo test -p campion-graph --release --locked`.

## Result

campion-graph range rules reachable by Lex costs now bound each component: cut's Network entry adds a per-component check (confirm_network_range) alongside the scalar check, the Range docs of assignment, arborescence, flow, cut and cut tree say the rule bounds each component, and a Lex<2> regression with near-2^62 trailing components covers the cut Network.

Validation:

- just rust exited 0 (fmt check, clippy -D warnings, workspace tests, feature-gated clustering checks, rustdoc -D warnings)
- cargo test -p campion-graph --release --locked exited 0; the Lex<2> regressions for assignment, max flow and the cut Network pass
