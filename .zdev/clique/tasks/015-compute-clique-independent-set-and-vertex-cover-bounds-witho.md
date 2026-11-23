+++
schema_version = 1
id = "clique-015"
key = "bound-only-entry-points"
area = "clique"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["clique-013", "clique-014"]
+++
# Compute clique, independent-set and vertex-cover bounds without solving

## Outcome

Public functions return a proven bound with its witness for maximum clique, maximum independent set and minimum vertex cover without searching, for callers that prune in an outer search or screen instances.

## Context

User decision of 2026-11-22: dual bounds serve uses beyond the optimal value, such as pruning when a solver runs inside an outer search, guaranteed gaps and quick screening. Reuse what `clique-013` and `mis-vc-lp-bound` report: the DSATUR colour count with its colouring for clique, and the NT LP bound with its witness for independent set and vertex cover. Keep each entry point a plain function beside its solver, documented with its cost and what it bounds.

## Done when

- [x] Each of the three problems has a public bound function returning the bound and its witness, documented on its algorithm page.
- [x] On small generated graphs each bound brackets the oracle's optimum on the correct side, and its witness passes the same check the solver's witness uses.

## Validation

- `just rust`

## Result

Add bound functions beside the maximum clique, maximum independent set and minimum vertex cover solvers. max_clique::bound returns the DSATUR colour count with its colouring. independent_set::bound and vertex_cover::bound return the double-clique-cover bound with its witness. Each is documented on its algorithm page with its cost. The greedy clique partition now tries each clique at most once per node, so the bound runs in O(n + m√n). Tests check that each bound brackets the oracle optimum and that its witness passes the solver's check.

Validation:

- just rust
