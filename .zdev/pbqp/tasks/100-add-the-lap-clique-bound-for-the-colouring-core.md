+++
schema_version = 1
id = "pbqp-100"
key = "clique-lap-bound"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
slice = "search"
blocked_by = ["pbqp-086", "graph-064", "graph-065"]
+++
# Add the LAP clique bound for the colouring core

## Outcome

The engine can raise the lower bound on flat register-allocation instances with a per-clique assignment bound, a minimum-cost assignment of each interference clique's nodes to capacity-one resources or an unbounded spill, kept as a redundant global slot with its own residual in the Δ state, as benchmark configuration `pbqp.dfs_bab_wdeg_edac_lap`, with a checked certificate and a `pol` proof step.

## Context

pbqp-045 found the five unproved compiler instances stuck at the root bound, because soft consistencies cannot raise the bound on a colouring core (`brief.md` question 15, [toulbar2-gap.md](../background/toulbar2-gap.md) §5). The brief's Adjacent algorithms section settles this bound: it dominates the spill-count bound and the clique cut of de Givry and Katsirelos; D16 allows a redundant global slot with its own residual in the Δ state (user decision, 2026-11-11); the certificate is that state plus the slot's integral duals; and the proof is a `pol` over clique at-most-one constraints derived from ∞ edges. So recognise the cliques and their capacity-one resources from the instance's ∞ entries, not from register names, by this rule: a clique is a set of nodes joined pairwise by edges; a resource of a clique is a set of (node, option) pairs, at most one per clique node, every two of which are an ∞ pair of the edge between their nodes; an option of a clique node in no resource, or in more than one, counts as unbounded spill for that clique, which drops constraints and so only weakens the bound. Bounds of different cliques are not added, because cliques may share nodes and their residual costs: the slot holds the maximum of the individual clique bounds. The LAP comes from `campion-graph`'s assignment workspace, and its forced-pair costs give per-option prunes without a solve per option (roadmap note section 2, A1 and A2). This is the implementation that colour-bound-question (pbqp-086) should measure against its other candidates and propose, and s5b-study (pbqp-089) evaluates it: the coordinator adds it as a blocker of pbqp-089 after import, and closes this task if 086 decides against it. Record the slot's contract, how it adds to c₀ and when it is recomputed, in D16. Read the [search slice](../slices/search.md).

## Boundaries

- The slot is computed on the costs the Δ state leaves, so c₀ plus the slot stays a lower bound, and moves that change those costs update or invalidate it.
- The slot is the maximum of individual clique bounds, never a sum over cliques.

## Done when

- [ ] `pbqp.dfs_bab_wdeg_edac_lap` uses the bound, and its documentation states the clique selection, the resource-recognition rule, how unsupported conflict patterns are treated, when the bound is recomputed and how the slot adds to c₀.
- [ ] A property test on brute-forceable instances shows that c₀ plus the slot never exceeds the optimum, the extended certificate checks, and every option pruned through forced-pair costs has no completion below the cutoff; a focused example shows the bound above EDAC's on a clique with more nodes than resources.
- [ ] A fixture with two cliques that share nodes shows the slot takes the larger clique bound and stays at most the optimum, and a fixture with an ∞ pattern that fits no resource shows that option treated as spill.
- [ ] Exactly one of: (a) proof mode logs the bound as a `pol` over derived clique at-most-one constraints, and VeriPB accepts the proofs on brute-forceable fixtures; or (b) proof mode refuses the configuration with a typed error, a test shows the refusal, and the task result records the derivation that failed.
- [ ] Manifests run it on the compiler and gap manifests with proven optima agreeing with toulbar2, and the task result reports the root bound on the five unproved compiler instances against the current root bound and the best known solutions, with nodes, time and cost per node against the default.

## Validation

- Run `just check` and `just veripb`.
- Run `just bench`, `just crosscheck-toulbar2` and the proof-check recipe on the new manifests from a clean checkout, on the M1 Max with one run at a time.
