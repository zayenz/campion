+++
schema_version = 1
id = "stable-matching-005"
key = "rotations"
area = "stable-matching"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["stable-matching-003"]
+++
# Add the rotation poset of stable marriage

## Outcome

For a stable marriage instance, every rotation and the precedence relation between rotations are found, and each closed set of the poset maps to a stable matching.

## Context

Read Irving, Leather and Gusfield 1987 and `cpkb:2017-siala-rotation-based-formulation-for-stable-matching` (brief "Sources"). Start from the proposer-optimal matching that Gale-Shapley gives, find every rotation by repeatedly breaking the matching, and derive the precedence relation between rotations. Eliminating the rotations of a closed set from the proposer-optimal matching gives a stable matching, and every stable matching arises from exactly one closed set; tests check that correspondence against the enumeration oracle. Lists may be incomplete. This is a building block for `optimal`, with no registry entry, command or manifest. The brief marks the O(n⁴) bound unverified, so the documentation does not state it without a source.

## Boundaries

- Stable marriage only; an instance with a capacity above one gives a typed error.

## Done when

- [x] On small generated instances, with complete and incomplete lists, the closed sets of the poset map one to one onto the oracle's stable matchings.
- [x] Hand-made instances from the literature give their known rotations and precedence.
- [x] A property test shows that relabelling the agents relabels the rotations and keeps the number of closed sets.
- [x] An instance with a capacity above one gives the typed error.

## Validation

- Run `just rust`.

## Result

Added the rotations module: rotation_poset builds the Gusfield-Irving rotation poset for one-to-one stable marriage in O(n + m log m), with closed-set to stable-matching conversion and a typed CapacityAboveOne error; tests cover oracle bijection on generated instances, Knuth's 4x4 instance, a cyclic 3x3 chain and relabelling invariance.

Validation:

- just rust passed (fmt --check, clippy -D warnings, workspace tests including 6 rotations tests and the module doctest, rustdoc -D warnings)
- Independent verification passed against snapshot W6e6aae9a7e30d9f5 at HEAD 4e6ea8c
