+++
schema_version = 1
id = "clique-014"
key = "mis-vc-lp-bound"
area = "clique"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["structure-023"]
+++
# Report the LP bound when an independent-set or vertex-cover search stops

## Outcome

A limit-stopped maximum independent set or minimum vertex cover solve reports the Nemhauser-Trotter LP bound as its `bound`, with a witness that a check verifies.

## Context

Follows the core outcome redesign (`structure-023`), which adds `bound`, `Direction` and the dual-witness parameter. `crates/campion-clique/src/independent_set.rs` returns `Feasible { bound: None }` when a limit stops it, although its kernel (`kernel.rs`, `doubled_relaxation`) has already computed the NT relaxation through a König cover of the double cover: once `reduce` settles, every residual node has value 1/2, so MIS ≤ `lift_gain` + ⌊n_kernel/2⌋, and each component also has a clique colour bound; report the tighter of the two. Vertex cover reports the complementary bound. Choose a witness a reader can check against the original graph, such as the half-integral LP solution or the König cover it came from.

## Done when

- [ ] A stopped independent-set solve reports a bound at least the size of its best set, and a stopped vertex-cover solve a bound at most its best cover, each with a witness that a check accepts and that rejects a tampered witness.
- [ ] On small generated graphs the bound is at least the oracle's maximum independent set (at most its minimum cover).
- [ ] The run record carries the bound and witness.

## Validation

- `just rust`
