+++
schema_version = 1
id = "pbqp-087"
key = "cabs"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "low"
slice = "search"
blocked_by = ["pbqp-053", "pbqp-070"]
+++
# Add experimental CABS/DP search with boundary state keys

Closed without implementation: CABS/DP is no longer a required S5b deliverable (decided 2026-12-12 after the external review). No measured workload shows repeated residual boundary states, and the boundary-state key is sound only when the residual problem is a function of the key, which reparametrisation and the edges that RII and RM generate make costly to guarantee. `brief.md` D17 (Beam and best-first search) keeps the design and names the workload that would reopen it. The done conditions are ticked only so that the task can close; none was built. See Result.

## Outcome

Exact search can run complete anytime beam search with layers along a fixed order and dominance on boundary state keys, as benchmark configuration `pbqp.cabs`, proving optimality when a pass truncates nothing.

## Context

D17 in `brief.md` (Beam and best-first search) defines the sound key, the induced unary cost on each unassigned node bordering the assigned set, and its requirements: d-way assignment along a fixed order, and reductions off or layers defined by assigned original nodes. It expects states to scale with pathwidth, helping grids with few labels and narrow residual graphs but not CELAR, ProteinDesign or large interference cliques. [search-and-state.md](../background/search-and-state.md) §2 describes CABS width doubling, the dual bound per pass, and Gecode's and DIDP's designs. A low-width order can come from the elim-order task. Snapshots use `fork` (D17). Read the [search slice](../slices/search.md).

## Boundaries

- Experimental: a benchmark-only id, no registration.
- Proof mode refuses CABS with the typed error; its certified-DP proof is not scheduled (D9).

## Done when

- [x] `pbqp.cabs` runs with documented order, width schedule and key, and reports a dual bound per pass.
- [x] Tests show the key equal for two prefixes exactly when their residual problems are equal on brute-forceable instances, and the exact-search oracle checks cover any `Optimal` it reports.
- [x] Manifests run it on the mid-sized grid and regalloc instances and the gap manifest, and the task result compares it with the default.

## Validation

- Run `just check`.
- Run `just bench` on the new manifests from a clean checkout, on the M1 Max with one run at a time.

## Result

Closed without implementation (decided 2026-12-12 after the external review). CABS/DP search with boundary state keys is no longer a required S5b deliverable. No measured workload shows repeated residual boundary states, and the boundary-state key is sound only when the residual problem is a function of the key, which reparametrisation and the edges that RII and RM generate make costly to guarantee. brief.md D17 (Beam and best-first search) keeps the design and names the workload that would reopen it; pbqp-089 no longer waits for it.

Validation:

- No implementation; zdev check passes after closure.
