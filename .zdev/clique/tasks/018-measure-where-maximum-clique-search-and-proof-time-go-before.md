+++
schema_version = 1
id = "clique-018"
key = "colouring-cost-experiment"
area = "clique"
status = "open"
complexity = "advanced"
afk = true
priority = "low"
blocked_by = ["clique-016", "clique-017"]
+++
# Measure where maximum-clique search and proof time go before changing the colouring

## Outcome

A documentation section reports, on the maximum-clique challenge set, how often proofs repeat colour classes, what per-node vector clones cost, and whether one Tomita MCS recolouring pass near the pruning threshold beats unchanged BBMC order, with a verifiable colouring behind every changed prune; the solver adopts recolouring only if it wins.

## Context

`clique-006` measured proof logging on G(n, 0.5) at n = 500: 1.9 s plain, 13.6 s with proof, a 688 MB proof and 71 s for VeriPB 3.0.2 to check it. Count repeated colour classes in such proofs before caching any derivation. `colour_classes` and `expand` in `crates/campion-clique/src/max_clique.rs` (around lines 300–340) clone candidate bitsets per node (`candidates.to_vec()`, `uncoloured.clone()`, `candidates.clone()`); profile those before introducing per-depth scratch buffers.

Then compare one Tomita MCS recolouring pass near the pruning threshold with the current BBMC order, on the challenge set from `default-bnb-challenge-set`, by nodes and time. Prosser's computational study (https://arxiv.org/abs/1207.4616) is a useful design for the comparison. Every prune the change alters must still come from a colouring the proof can log, following Gocht, McCreesh and Nordström (CP 2020; cpkb `2020-gocht-certifying-solvers-for-clique-and-maximum-common`).

## Boundaries

- No MaxSAT inference and no proofs for kernel folds.
- Keep BBMC order as the default unless the measurement shows a gain in both nodes and time on the challenge set.

## Done when

- [ ] The documentation reports repeated colour classes in the n = 500 proof and the cost of per-node clones from a profile.
- [ ] It compares MCS recolouring with BBMC order on the challenge set by nodes and time, from release runs, and states the decision.
- [ ] If recolouring is adopted, VeriPB accepts proofs of finished and stopped solves with it, and the oracle tests pass.

## Validation

- `just rust`
- `just veripb` if the solver changes.
