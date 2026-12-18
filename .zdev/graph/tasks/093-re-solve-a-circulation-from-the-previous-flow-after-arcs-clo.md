+++
schema_version = 1
id = "graph-093"
key = "circulation-repair"
area = "graph"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = ["graph-057"]
+++
# Re-solve a circulation from the previous flow after arcs close

## Outcome

The circulation of graph-057 runs on a reusable workspace that re-solves from its previous flow after arc upper bounds change. For each arc whose lower bound is below its upper bound and whose flow sits at one of them, it reports whether some feasible circulation moves that flow off the bound. The witness is the strongly connected components of the residual graph, and on demand the set of nodes that one end reaches in the residual graph, which separates it from the other end. A failed repair returns a barrier that `Instance::check_barrier` accepts for the current bounds.

## Context

vallmo's CP solver will propagate global cardinality to domain consistency on Régin's flow model (variables to values, value arcs bounded by the cardinalities): a value is removed from a variable when its arc carries no flow in any feasible circulation. A learning solver must also explain each removal, so a component number alone is not enough: the caller needs the residual-reachable set that separates the arc's ends, or the barrier of a failed repair (Downing, Feydy and Stuckey, CPAIOR 2012, "Explaining flow-based propagation", https://doi.org/10.1007/978-3-642-29828-8_10). Régin repairs the previous flow after deletions instead of solving from zero; Nightingale measured incremental flow at a mean of 4.11× on the extended global cardinality constraint. Domains only shrink between calls on one branch, so the usual change is a fall in upper bounds, often to zero. After backtracking the caller passes bounds that rose again, and the result must still be correct. The review note `.zdev/_notes/review-2026-11-14.md` deferred "flow workspace re-solve under a view" until a consumer appeared; this is that consumer. The external review of 2026-12-12 ranked this task the graph area's first piece of work.

Design. Today `circulation::solve` (`crates/campion-graph/src/circulation.rs:120`) builds a `Reduction` and a fresh `FlowWorkspace` (Dinic, `crates/campion-graph/src/flow/dinic.rs`) on every call. The workspace instead keeps an immutable topology built once, and arrays for the previous flow, the residual capacities, the node excesses and the discharge scratch. A re-solve clamps each arc's flow into its new bounds, which leaves excesses at the clamped arcs' ends, restores conservation by sending residual flow from excess to deficit, and only then inspects components. If the repair cannot restore feasibility, the barrier must be checkable against the current input, not the previous one. If deriving it from the warm repair complicates the proof, cold-solve the failure path with `circulation::solve` first and keep warm repair for the feasible path. The main risk is a stale residual arc, most likely after a capacity increase.

Which arcs to report. An arc whose lower and upper bounds are equal is always fixed. For an arc with lower < upper whose flow sits at a bound, the residual graph has only one direction of that arc, and the flow can move off the bound exactly when the arc's two ends lie in the same strongly connected component of the residual graph. This does not hold for arcs with flow strictly between their bounds: with zero supplies, u→v in [0,2] and v→u fixed to 1 fix both flows at 1, yet residual reachability runs both ways between u and v. So report only arcs with lower < upper at a bound. Régin's variable-value arcs have bounds [0,1] and always sit at one, which is all global cardinality needs. Compute the components with `SccWorkspace::solve_in` (`crates/campion-graph/src/scc.rs:252`), which already takes a view. This is a building block with no command or registry entry of its own.

## Boundaries

- Keep the results of graph-057's circulation calls unchanged.
- Do not add value elimination, explanation clauses or any other constraint-propagation rule; that belongs to vallmo. The graph API returns flows, component labels, reachable sets and barriers.

## Done when

- [x] Once warm, a re-solve allocates nothing, shown by a test with a counting allocator. Recovering a separating set on demand may write into a caller-owned buffer.
- [x] A differential test applies random sequences of upper-bound decreases, and increases after a simulated rollback, to generated networks. Every re-solve agrees with `circulation::solve` from scratch on feasibility; feasible results pass graph-057's flow checker and infeasible results return a barrier that `Instance::check_barrier` accepts for the current bounds.
- [x] For arcs with lower < upper at a bound, whether the flow can move off it agrees with a brute-force oracle over all integer feasible circulations on tiny networks, including arcs whose flow lies strictly between their bounds (the u→v [0,2], v→u [1,1] case among them) and arcs whose bounds are equal, neither of which is reported. The residual component labels agree with `SccWorkspace` run on an explicitly built residual digraph.
- [x] For an arc reported fixed, the recovered set contains one end and not the other, and no residual arc leaves it.
- [x] On a sequence of single-arc closures, counters show that a re-solve both augments less and touches fewer arcs than a solve from scratch; the test or a short note in the module documentation states both figures.

## Validation

- Run `just rust`.

## Result

CirculationWorkspace re-solves a circulation from the previous flow after upper bounds change, with barriers valid for the current bounds, residual SCC labels, can_leave_bound and separating sets, allocating nothing once warm

Validation:

- just rust passed; differential, oracle and allocation tests; independent verifier passed
