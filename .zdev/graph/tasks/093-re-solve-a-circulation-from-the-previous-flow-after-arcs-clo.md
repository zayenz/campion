+++
schema_version = 1
id = "graph-093"
key = "circulation-repair"
area = "graph"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["graph-057"]
+++
# Re-solve a circulation from the previous flow after arcs close

## Outcome

The circulation of graph-057 runs on a reusable workspace that re-solves from its previous flow after arc upper bounds fall. For each arc whose lower bound is below its upper bound and whose flow sits at one of them, it reports whether some feasible circulation moves that flow off the bound, with the strongly connected components of the residual graph as the witness.

## Context

vallmo's CP solver will propagate global cardinality to domain consistency on Régin's flow model (variables to values, value arcs bounded by the cardinalities): a value is removed from a variable when its arc carries no flow in any feasible circulation, and the removal is explained by the residual strongly connected components or the cut found by a failed repair (Downing, Feydy and Stuckey, CPAIOR 2012, `Explaining flow-based propagation`). Régin repairs the previous flow after deletions instead of solving from zero; Nightingale measured incremental flow at a mean of 4.11× on the extended global cardinality constraint. Domains only shrink between calls on one branch, so the change is a fall in upper bounds, often to zero; the caller may also pass bounds that rose again after backtracking, which must still give a correct result. The review note `.zdev/_notes/review-2026-11-14.md` deferred "flow workspace re-solve under a view" until a consumer appeared; this is that consumer. Build on graph-057's reduction to one maximum flow on the Dinic workspace (`crates/campion-graph/src/flow/dinic.rs`). An arc whose lower and upper bounds are equal is always fixed. For an arc with lower < upper whose flow sits at a bound, the residual graph has only one direction of that arc, and the flow can move off the bound exactly when the arc's two ends lie in the same strongly connected component of the residual graph. This does not hold for arcs with flow strictly between their bounds: arcs u→v in [0,2] and v→u in [1,1] fix both flows at 1, yet u and v share a component. So report only arcs with lower < upper at a bound. Régin's variable-value arcs have bounds [0,1] and always sit at one, which is all global cardinality needs. This is a building block with no command or registry entry of its own.

## Boundaries

- Keep the results of graph-057's circulation calls unchanged.
- Do not add value elimination or any other constraint-propagation rule; that belongs to vallmo.

## Done when

- [ ] Once warm, a re-solve allocates nothing, shown by a test with a counting allocator.
- [ ] A differential test applies random sequences of upper-bound decreases and increases to generated networks, and every re-solve agrees with a solve from scratch on feasibility; feasible results pass graph-057's flow checker and infeasible results return a barrier its checker accepts.
- [ ] For arcs with lower < upper at a bound, whether the flow can move off it agrees with a brute-force oracle over all integer feasible circulations on tiny networks, including arcs whose flow lies strictly between their bounds and arcs whose bounds are equal, neither of which is reported. The residual component labels agree with `SccWorkspace` run on an explicitly built residual digraph.
- [ ] A re-solve after one arc closes does less augmenting work than a solve from scratch, shown by a counter.

## Validation

- Run `just rust`.
