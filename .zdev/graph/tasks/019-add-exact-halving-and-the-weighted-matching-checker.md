+++
schema_version = 1
id = "graph-019"
key = "weighted-checker"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-011"]
+++
# Add exact halving and the weighted matching checker

## Outcome

`campion-core` offers exact halving for blossom duals, and `campion-graph` has an independent checker that confirms a weighted matching is optimal from its duals, plus a brute-force weighted oracle.

## Context

Read "Integer and float duals" and "Certificates" in [matching.md](../background/matching.md). The checker comes before the algorithm so that the blossom is tested against something it did not write. The certificate is vertex duals, stored doubled, and a laminar family of blossoms with duals. `Cost` is in `crates/campion-core/src/cost.rs`. Add `half` as a sub-trait, per the brief's "Halving" decision, for `i64` and `f64`.

## Done when

- [x] `half` is exact for even `i64` values, panics on odd ones as a caller bug, and is tested for both cost types.
- [x] The checker accepts hand-built optimal examples in both modes, and rejects a wrong dual, a slack violation and a non-laminar family. In maximum weight mode it requires non-negative vertex duals and a zero dual on every unmatched node. In maximum cardinality mode vertex duals may be negative, and every unmatched node must carry `min(0, smallest vertex dual)`, the rule in van Rantwijk's `verifyOptimum`, which proves maximum size. Tests cover both rules.
- [x] A brute-force oracle gives the maximum weight matching on small graphs, with and without the maximum cardinality requirement.

## Validation

- Run `just rust`.

## Result

Added HalvableCost with half for i64 and f64, the weighted matching checker with vertex duals and a laminar blossom family, and brute-force weighted oracles for both modes. One deliberate departure from this task's text: the verifyOptimum free-node rule does not prove maximum size. On path 0-1-2-3 with weights 1, 10, 1, matching only the middle edge passes it with doubled duals 0, 10, 10, 0. So check_maximum_cardinality keeps the rule and also takes a barrier, checked by Tutte-Berge on the finite edges. The verifier reproduced the counterexample against van Rantwijk's source.

Validation:

- just rust passed
- just check passed
- just msrv passed
- zdev check graph passed
- git diff --check passed
- Independent verifier passed; 14 deliberate mutations caught; counterexample reproduced against verifyOptimum
