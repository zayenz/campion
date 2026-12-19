+++
schema_version = 1
id = "clique-018"
key = "colouring-cost-experiment"
area = "clique"
status = "done"
complexity = "advanced"
afk = true
priority = "low"
blocked_by = ["clique-016", "clique-017", "clique-020"]
+++
# Measure where maximum-clique search and proof time go before changing the colouring

## Outcome

A documentation section reports, on the maximum-clique challenge set, how often proofs repeat colour classes, what per-node vector clones cost, and whether one Tomita MCS recolouring pass near the pruning threshold beats unchanged BBMC order, with a verifiable colouring behind every changed prune; the solver adopts recolouring only if it wins.

## Context

`clique-006` measured proof logging on G(n, 0.5) at n = 500: 1.9 s plain, 13.6 s with proof, a 688 MB proof and 71 s for VeriPB 3.0.2 to check it. Count repeated colour classes in such proofs before caching any derivation. `colour_classes` and `expand` in `crates/campion-clique/src/max_clique.rs` (around lines 300–340) clone candidate bitsets per node (`candidates.to_vec()`, `uncoloured.clone()`, `candidates.clone()`); profile those before introducing per-depth scratch buffers.

Then compare one Tomita MCS recolouring pass near the pruning threshold with the current BBMC order, on the challenge set from clique-016, by nodes and time. Prosser's computational study (https://arxiv.org/abs/1207.4616) is a useful design for the comparison. Every prune the change alters must still come from a colouring the proof can log, following Gocht, McCreesh and Nordström (CP 2020; cpkb `2020-gocht-certifying-solvers-for-clique-and-maximum-common`).

## Boundaries

- No MaxSAT inference and no proofs for kernel folds.
- Keep BBMC order as the default unless the measurement shows a gain in both nodes and time on the challenge set.

## Done when

- [x] The documentation reports repeated colour classes in the n = 500 proof and the cost of per-node clones from a profile.
- [x] It compares MCS recolouring with BBMC order on the challenge set by nodes and time, from release runs, and states the decision.
- [x] If recolouring is adopted, VeriPB accepts proofs of finished and stopped solves with it, and the oracle tests pass.

## Validation

- `just rust`
- `just veripb` if the solver changes.

## Result

Measured proof cost on G(500,0.5) (formatting 6.7x search, VeriPB 36x; pol lines 87% of bytes; at-most-one derivation 63% of samples), repeated colour classes, and per-node copies (buffer reuse cuts 55-61% of instructions per node). Built MCS Re-NUMBER recolouring: nodes -32% but instructions +64% and user CPU +60% on the challenge manifest, so BBMC colouring is kept; no solver change. New section 'Where search and proof time go' in docs/algorithms/clique-max-clique.md; evidence in campion-evidence/campion/clique-018.

Validation:

- Verifier recomputed every figure from the evidence; git diff --check clean; campion-clique doc tests pass; implementer's just rust exit 0; recolouring variant passed clique tests and VeriPB; identical staged diff on main.
