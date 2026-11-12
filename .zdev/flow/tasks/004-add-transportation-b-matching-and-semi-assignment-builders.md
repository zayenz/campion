+++
schema_version = 1
id = "flow-004"
key = "builders"
area = "flow"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["flow-003"]
+++
# Add transportation, b-matching and semi-assignment builders

## Outcome

Transportation, bipartite b-matching and semi-assignment problems are built over `Network` and solved by SSP, and each result reads back in the problem's own terms.

## Context

Roadmap section 3, row F3, in [roadmap-2026-11.md](../../_notes/roadmap-2026-11.md): semi-assignment is the core of a global cardinality constraint with costs (`cpkb:2024-schmied-efficient-implementation-of-the-global-cardinali`), which vallmo will embed, so the builders keep the SSP workspace reachable instead of hiding it. A builder has no solver id, command or manifest of its own. Where a problem coincides with assignment, `campion_graph::assignment::minimum_assignment` is the second algorithm: transportation with unit supplies and demands on a square instance, and semi-assignment with unit column capacities and as many columns as rows.

The problems are settled as follows:

- Transportation: balanced supplies and demands met exactly, with non-negative shipments, at least cost. Unbalanced totals give a typed error.
- Bipartite b-matching: a perfect b-matching, in which each node's degree is exactly its b, at least cost. If none exists, the outcome is infeasible.
- Semi-assignment: each row assigned to exactly one column, each column's count within its quota [lower, upper], at least cost.

## Done when

- [x] Each builder's result agrees with the oracle on small generated instances, and its solution read back (shipments, chosen edges or assigned columns) meets the problem's constraints and has the reported cost.
- [x] One hand-made example per builder tells its definition from the nearby variant: a transportation instance where shipping less than a demand would be cheaper, a b-matching instance whose cheapest degree-bounded matching is not perfect, and a semi-assignment instance whose column lower quota forces a dearer assignment.
- [x] Transportation with unit supplies and demands, and semi-assignment with unit quotas, give the same cost as `campion_graph::assignment` on generated square instances.
- [x] Unbalanced transportation totals give a typed error, and an instance with no solution gives an infeasible outcome with its cut.
- [x] A property test shows that permuting rows and columns leaves the optimal cost unchanged.
- [x] The SSP documentation page describes the builders.

## Validation

- Run `just rust`.

## Result

Add transportation, b-matching and semi-assignment builders on the SSP network, with read-backs of shipments, chosen links and columns, optimality and infeasibility certificates, and documentation in flow-ssp.md

Validation:

- just rust passed: fmt check, clippy -D warnings, workspace tests including all 10 tests in crates/campion-flow/tests/bipartite.rs and the module doctest, rustdoc -D warnings
- Independent verification against snapshot W82ce2b4c84746194 passed with no findings
