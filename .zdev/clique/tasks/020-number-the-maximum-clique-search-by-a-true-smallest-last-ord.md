+++
schema_version = 1
id = "clique-020"
key = "smallest-last-search-order"
area = "clique"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = []
+++
# Number the maximum-clique search by a true smallest-last order and re-pick the hard instances

## Outcome

The maximum-clique branch and bound numbers its candidates by a true smallest-last (minimum-width) order, as MCS and BBMC do, and the reference and challenge manifests and their documentation report node counts and times measured under that order, with the challenge set again holding instances that are hard for the fixed solver.

## Context

`search_order` in `crates/campion-clique/src/max_clique.rs` reverses the order from `degeneracy::core_decomposition` (`crates/campion-graph/src/degeneracy.rs`). That peeling lowers a neighbour's priority only while it exceeds the current core number (line 117), so within a core level nodes are not removed by remaining degree; the result is a valid degeneracy order but not the smallest-last order the rustdoc and docs/algorithms/clique-max-clique.md describe. Planning for clique-018 (evidence in ~/projects/campion-evidence/campion/clique-018/planner-1-blocker.md) ran a scratch Python BBMC with a true smallest-last order (ties to the lowest id) and reproduced Prosser's BBMC2 node counts (https://arxiv.org/abs/1207.4616, Table 4): MANN_a27 38,019, san200_0.9_1 70, san200_0.9_2 65,126, san200_0.9_3 13,014 nodes. With campion's order the same scratch solver hit a 3,000,000-node limit on san200_0.9_2, where campion needs 17,239,590 nodes. The k-core prefix split that drops nodes below the incumbent size must keep working. If the challenge set becomes easy, re-pick hard instances, for example from Prosser's Table 2 set (brock400_x, p_hat500-3, sanr200_0.9, san400_0.9_1), keeping the challenge manifest's conventions from clique-016. The user chose on 2026-12-18 to fix the order before clique-018 compares colourings.

## Boundaries

- Keep the BBMC colouring itself unchanged; recolouring belongs to clique-018.
- Keep `core_decomposition`'s public contract (core numbers and a degeneracy order) correct for its other callers; add a separate smallest-last order where it is cleanest rather than changing what existing callers receive unless they all benefit.
- Proof logging and the stopped-solve bound from clique-017 must keep working with the new order.

## Done when

- [ ] The search order is a true smallest-last order, and a test pins that property on a small graph where the current peeling order differs.
- [ ] Release runs on the reference and challenge manifests report nodes and times under the new order, and the challenge manifest and docs/algorithms/clique-max-clique.md name instances that stay hard for the fixed solver.
- [ ] VeriPB accepts proofs of finished and stopped solves with the new order, and the oracle tests pass.

## Validation

- `just rust`
- `just veripb`
