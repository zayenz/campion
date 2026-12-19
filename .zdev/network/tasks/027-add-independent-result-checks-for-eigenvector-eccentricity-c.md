+++
schema_version = 1
id = "network-027"
key = "network-workspace-checks"
area = "network"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["network-026"]
+++
# Check eigenvector centrality by its residual and eccentricities by Takes-Kosters bounds

## Outcome

Eigenvector centrality and eccentricity results each have a check method on their model that confirms them without trusting the solve, and whose documentation states exactly what a passing check establishes.

## Context

`docs/conventions.md` lists `EigenvectorWorkspace` and `EccentricityWorkspace` as gaps: the first reports a residual with no check, the second has no check. Closeness and betweenness cannot be certified the same way and have their own task in this area. `campion-network` has no `SolutionChecker` implementation (network-026 records that), so these are model methods in the form network-026 settles, `check_<certificate>` on `pagerank::Links` and `distance::Instance`.

Split by what each check can verify (decided 2026-12-12 after the external review):

- **Eigenvector** (`crates/campion-network/src/eigenvector.rs`). The check multiplies Ax in its own loop over `Links::arcs`, not through the solver's buffers, and confirms that the graph is connected and undirected, every score is positive, ‖x‖₂ = 1 within a stated rounding tolerance, and the reported eigenvalue and residual ‖Ax − λx‖₂ match the recomputed ones within that tolerance. A small residual does not bound the distance from the exact centrality without the spectral gap, which neither side knows; the module documentation already says so (`eigenvector.rs`, end of "The algorithm"), and the check's documentation must say the same rather than claim a vector-error bound. An unconverged result passes or fails on the same terms; the check reports the residual it confirmed.
- **Eccentricity** (`crates/campion-network/src/eccentricity.rs`). On an undirected graph the solve runs Takes-Kosters bounding: each search from v with eccentricity e(v) bounds every w by max(d(v, w), e(v) − d(v, w)) ≤ e(w) ≤ e(v) + d(v, w). Record the sources the solve searched in the result, in a reused buffer so that a warmed `EccentricityWorkspace` still allocates nothing. The check searches from each recorded source with its own crate-internal `distance::SearchWorkspace`, recomputes the bounds, and then searches from every node whose bounds do not yet meet. It confirms that each claimed eccentricity equals the closed bounds. A wrong or short source list costs the check extra searches but cannot make a wrong result pass. On a digraph the solve searches from every node, so the check does the same.

A check shares at most the single-source search with the solve, as `diameter::check` does (`diameter/check.rs:1-2`); it does not call the solve or its bounding loop.

## Boundaries

- Keep both solve loops allocation-free once warm; checks may allocate.
- Do not change the iteration, convergence criterion, tie-breaking or the order of searches.
- Closeness and betweenness are out of scope.

## Done when

- [x] A check method confirms an eigenvector result as described, and its documentation states that it confirms the residual and the normalisation, not an error bound on the scores.
- [x] Eccentricity results carry the searched sources, and a check method confirms every eccentricity from those sources plus a search per node left uncertified.
- [x] Tests show that valid results pass and that a tampered score, eigenvalue, residual, eccentricity or source list either fails or, for the source list, still yields a correct verdict.
- [x] The counting-allocator test of `EccentricityWorkspace` still shows no allocation once warm.
- [x] The `docs/conventions.md` workspace table names both checks and states what each establishes.

## Validation

- cargo test -p campion-network --locked
- just rust

## Result

Added check_eigenvector (residual and normalisation confirmed from the scores alone, allowance scaled by recomputed lambda+r) and check_eccentricities (independent Takes-Kosters bounding seeded by the reported sources), with tamper tests and proptests; a warm EccentricityWorkspace reserves a source per node so it never allocates; conventions rows updated.

Validation:

- Worktree verifier: just rust exit 0 (288 suites); focused recheck of the sources fix passed (eccentricity_allocation 5/5, public-API probe 0 allocations); identical staged diff on main.
