+++
schema_version = 1
id = "graph-080"
key = "vertex-cover-approximation"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "low"
blocked_by = []
+++
# Add vertex cover approximations

## Outcome

Library functions give a 2-approximate vertex cover from a maximal matching and Bar-Yehuda-Even's weighted 2-approximation.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Exact vertex cover and the Nemhauser-Trotter kernel belong to the `clique` area (`.zdev/clique/brief.md`, task `kernel`); this task does not build the kernel. Weights are finite non-negative integers, as the weighted guarantee needs; negative weights are rejected. Sums use the brief's "Overflow" rule. It is a building block, with no registry entry, command or manifest ("Registered or not" in the brief's [Classical toolbox](../brief.md#classical-toolbox-2026-11-11)).

## Done when

- [x] Both approximations return covers, checked independently, within twice a brute-force optimum on small generated graphs, weighted where it applies.
- [x] Weights whose sums could overflow give an error.
- [x] A negative weight gives a typed error.

## Validation

- Run `just rust`.

## Result

Added matching_cover (greedy maximal matching, 2-approximation with matching lower bound) and local_ratio_cover (Bar-Yehuda-Even local ratio with per-edge packing) with typed errors for negative weights, wrong weight counts and weight-sum overflow.

Validation:

- just rust passed (fmt check, clippy -D warnings, workspace tests, rustdoc -D warnings)
- vertex_cover tests (5) and doctest passed against brute-force optima on generated graphs with self-loops and parallel edges
