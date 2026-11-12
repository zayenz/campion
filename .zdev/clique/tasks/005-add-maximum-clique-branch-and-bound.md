+++
schema_version = 1
id = "clique-005"
key = "max-clique"
area = "clique"
status = "done"
complexity = "advanced"
afk = true
blocked_by = ["clique-001", "clique-002", "graph-041", "graph-042"]
+++
# Add maximum clique branch and bound

## Outcome

`clique.max_clique` finds a maximum clique by MCS/BBMC-style branch and bound over `BitGraph` candidate sets with greedy colouring bounds and a degeneracy initial order, and `Limits` stop it with `Feasible` or `Unknown`.

## Context

The brief settles the solver: branch and bound with greedy colouring bounds over bitsets in the MCS/BBMC style (Prosser, https://arxiv.org/abs/1207.4616, compares MCQ, MCR, MCS and BBMC), the k-core and degeneracy order for the initial order and for pruning, and greedy colouring for the initial bound, both from `campion-graph` (graph area, G9). It honours `Limits` and reports `Feasible` with the incumbent, or `Unknown`, when a limit stops it. Keep each colour-bound prune and each closed subtree a distinct step, because clique-proof turns them into proof steps (Gocht et al. CP 2020).

## Boundaries

- No proof logging yet; that is clique-proof.
- Unweighted only (brief).

## Done when

- [x] `clique.max_clique` agrees with `clique.brute_force` on G(n,p) graphs at several densities, every result passes the checker, and a property test over permuted vertex ids leaves the optimum unchanged.
- [x] Tests show a node limit stopping the search at the same point on every run with `Feasible` or `Unknown`, and a time limit stopping it.
- [x] The runner adapter and `campion clique solve` reach it, and its documentation states the initial order, the colouring bound, the branching rule and the pruning.

## Validation

- Run `just rust`.

## Result

Added the BBMC-style branch-and-bound maximum clique solver (clique.max_clique) with k-core filtering, greedy colouring bounds, node and time limits, a runner adapter, and CLI access via 'campion clique solve --algorithm branch-and-bound'.

Validation:

- just rust passed (fmt, clippy -D warnings, workspace tests including oracle agreement with clique.brute_force on G(n,p) graphs, limit tests and CLI tests, docs -D warnings)
- Independent verification of snapshot W33d1b4fc43202dd9 passed with no findings
