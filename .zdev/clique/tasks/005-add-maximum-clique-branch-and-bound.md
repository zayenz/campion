+++
schema_version = 1
id = "clique-005"
key = "max-clique"
area = "clique"
status = "open"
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

- [ ] `clique.max_clique` agrees with `clique.brute_force` on G(n,p) graphs at several densities, every result passes the checker, and a property test over permuted vertex ids leaves the optimum unchanged.
- [ ] Tests show a node limit stopping the search at the same point on every run with `Feasible` or `Unknown`, and a time limit stopping it.
- [ ] The runner adapter and `campion clique solve` reach it, and its documentation states the initial order, the colouring bound, the branching rule and the pruning.

## Validation

- Run `just rust`.
