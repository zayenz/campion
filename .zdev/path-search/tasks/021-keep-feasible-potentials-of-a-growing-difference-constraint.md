+++
schema_version = 1
id = "path-search-021"
key = "incremental-difference"
area = "path-search"
status = "done"
complexity = "advanced"
afk = true
priority = "low"
blocked_by = []
+++
# Keep feasible potentials of a growing difference-constraint graph

## Outcome

A workspace holds a feasible system of difference constraints x_j − x_i ≤ w. Adding a constraint either repairs the potentials so that every constraint holds, or rejects the constraint and returns a negative cycle through it, leaving the system and its potentials as they were before the addition. Additions can be undone in LIFO order back to a mark.

## Context

Precedence and difference-logic propagators in CP and SMT solvers keep feasible potentials and repair them per added edge, Dijkstra-style over the affected nodes, instead of rerunning Bellman-Ford (Cotton and Maler, SAT 2006; Schutt and Stuckey, `Incremental satisfiability and implication for UTVPI constraints`, 2010). The negative cycle is the conflict explanation, and the predecessor edge explains a bound. vallmo's CP solver will use this for temporal constraints. The review note `.zdev/_notes/review-2026-11-14.md` deferred an incremental temporal network until vallmo asked; this is that request. Undoing additions follows `RollbackUnionFind` (`crates/campion-graph/src/rollback_union_find.rs`, `mark` and `rollback`). Removing constraints never invalidates feasible potentials, so rollback may keep the current ones. Repeated additions and rollbacks can still drift potentials without bound: alternately add x₁ − x₀ ≤ −W, roll back, add x₀ − x₁ ≤ −W, and repeat. So the workspace keeps every potential within a bound derived from the range checked on entry. The policy that keeps them there, such as normalising or recomputing from the current constraints when the bound would be exceeded, is the implementer's choice, and the page states it. Costs are `i64`, with the range checked on entry as "Overflow" in the graph brief requires. This is a building block with no command or registry entry of its own.

## Boundaries

- Do not add bound propagation or any other constraint-propagation rule; that belongs to vallmo.

## Done when

- [x] A differential test applies random sequences of additions and rollbacks to generated systems: after every step the workspace reports acceptance exactly when Bellman-Ford on the current constraints plus the new one finds no negative cycle, its potentials satisfy every current constraint, a rejected addition leaves the constraints, potentials and marks as they were, and a returned cycle is negative and contains the rejected constraint.
- [x] An addition that keeps the potentials feasible changes no potential, and one that needs repair relabels only nodes whose potential changes, shown by a counter; a normalisation or recomputation that the bound policy triggers is counted separately.
- [x] Many alternating additions and rollbacks of opposing constraints keep every potential within the stated bound.
- [x] Once warm, additions and rollbacks within the capacity already reached allocate nothing, shown by a test with a counting allocator.
- [x] Costs that could overflow are refused with a typed error.

## Validation

- Run `just rust`.

## Result

Add incremental difference constraints with Cotton-Maler potential repair, negative-cycle explanations, rollback marks and bounded potentials with full recomputation

Validation:

- just rust exited 0 (fmt, clippy -D warnings, workspace tests including the new difference-constraint tests and doctest, experimental-feature checks, rustdoc -D warnings)
- Independent verification passed against snapshot W97ada35bb868ec87
