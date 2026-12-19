+++
schema_version = 1
id = "path-search-025"
key = "lex-range"
area = "path-search"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = []
+++
# Refuse lexicographic weights the range rule cannot keep exact

## Outcome

Every generic path-search algorithm either refuses vector (`Lex`) weights at the instance boundary with a typed `PathError`, or returns an exact answer for them, in debug and release builds; the known counterexample can no longer produce a wrong shortest path that its own check accepts.

## Context

The range rule in `crates/campion-path-search/src/single_source.rs` (module section "Range", and `largest_magnitude`/`distance_limit` at about lines 351–377) takes W as the largest weight magnitude in the cost's own order and doubles it. For scalar costs that bounds every sum. For `Lex<K>` it bounds only the leading priority: a weight that is small in lexicographic order can carry a huge trailing component. `Lex::plus` (`crates/campion-core/src/cost/lex.rs`, `narrowed` and `narrow_trailing`, about lines 126–149) adds componentwise in `i128` and narrows trailing components back to `i64` with a `debug_assert`, clamping to `i64::MIN`/`i64::MAX` in release.

The coordinator reproduced a wrong answer in a release build on 2026-12-12, from the external review (section 1A). Use `Lex<2>`, m = 2⁶² + 1, source 0, and directed edges 0→1 (0, m), 1→2 (0, m), 2→3 (1, −m), 0→3 (1, m − 1), 3→0 (2, 0). Every weight is lexicographically non-negative and the largest is (2, 0), so `Instance::directed` accepts it. The chain 0→1→2→3 costs exactly (1, m), but at node 2 the trailing sum 2m exceeds `i64::MAX` by 3 and clamps, so `dijkstra::shortest_paths` returns (1, m − 3) at node 3 with parent `EdgeId(2)`. The optimum is (1, m − 1) through `EdgeId(3)`. `check_shortest_paths` returns `Ok`, because it repeats the same clamped additions. Debug builds hit the `debug_assert` instead.

The generic algorithms that build on `single_source::Instance<C>` and its `distance_limit` are `dijkstra`, `bellman_ford`, `dag_paths` (shortest and longest), `all_pairs`, `floyd_warshall`, `johnson`, `brute_force` and the checks in `single_source/check.rs`. A*, bidirectional Dijkstra, Yen, contraction hierarchies, the minimum mean and ratio cycles and `DifferenceConstraints` take `i64` only and are not affected; confirm that while working. `Cost::components()` returns `Some` for `Lex` and `None` for scalars, which gives the guard a hook. No crate in the workspace runs path search on `Lex` today.

Two fixes are acceptable. The simpler is to refuse, in `Instance::with_valid_weights`, any cost whose `components()` is `Some`, with a new `PathError` variant that names the unsupported cost. The other is a per-component range rule: apply the scalar rule to each component's largest magnitude and extend the module's range proof to every component of every sum, including Bellman-Ford's negative-cycle stop (a negative cycle can drive a trailing component down while the leading one stays put) and the checks' distance limit. Prefer the refusal unless the per-component proof is short and complete.

## Boundaries

- Change `campion-path-search` only. Do not change `Lex` or its narrowing in `campion-core`; a pbqp task handles core's release guard, and the graph area handles assignment's range check.
- Keep scalar behaviour (`i64`, `i128`, `f64`) and the documented ranges unchanged.
- Leave uses of `Lex` that only compare and never add, elsewhere in the workspace, untouched.

## Done when

- [x] Instance construction refuses unsupported vector weights with a typed `PathError`, or the per-component rule makes every generic algorithm exact on them, and the `single_source` range documentation states which.
- [x] A regression test runs the counterexample from the Context through `dijkstra::shortest_paths`, and through `bellman_ford` and `dag_paths` or `all_pairs` where the instance shape allows, and passes in both debug and release builds: either a typed refusal or distance (1, m − 1) at node 3 through `EdgeId(3)`.
- [x] If the refusal is chosen, a test shows that a `Lex` instance is refused by `Instance::directed` and `Instance::undirected`; if the per-component rule is chosen, a test shows Bellman-Ford reports a negative cycle whose leading components sum to zero without any trailing component saturating.

## Validation

- Run `cargo test -p campion-path-search --locked` and `cargo test -p campion-path-search --release --locked`.
- Run `just check`.

## Result

The refusal landed in 24261b4: single_source and all_pairs instances refuse any cost whose components() is Some (Lex) with PathError::VectorWeights before the range rule, so every generic solve and check refuses Lex; the # Range section states it. This task made the constructor docs list the scalar check in code order, reworded the VectorWeights doc, and added an all_pairs undirected assertion to the counterexample regression test.

Validation:

- Verifier: full-code reachability review; cargo test -p campion-path-search (debug) and the dijkstra test in release pass; clippy and rustdoc -D warnings clean; identical staged diff on main.
