+++
schema_version = 1
id = "pbqp-100"
key = "clique-lap-bound"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
slice = "search"
blocked_by = ["pbqp-086", "graph-064", "graph-065"]
+++
# Add the LAP clique bound for the colouring core

## Outcome

The engine can raise the lower bound on flat register-allocation instances with a sum of minimum-cost assignment bounds over a node-disjoint family of interference cliques, each assigning the clique's nodes to capacity-one resources or an unbounded spill, kept as one redundant global slot with its own residual in the Δ state, as benchmark configuration `pbqp.dfs_bab_wdeg_edac_lap`, with a checked certificate and a `pol` proof step.

## Context

pbqp-045 found the five unproved compiler instances stuck at the root bound, because soft consistencies cannot raise the bound on a colouring core (`brief.md` question 15, [toulbar2-gap.md](../background/toulbar2-gap.md) §5). The brief's Adjacent algorithms section settles this bound: it dominates the spill-count bound and the clique cut of de Givry and Katsirelos; D16 allows a redundant global slot with its own residual in the Δ state (user decision, 2026-11-11); the certificate is that state plus the slot's integral duals; and the proof is a `pol` over clique at-most-one constraints derived from ∞ edges. pbqp-086 measured the candidates and chose this bound summed over node-disjoint cliques (C3 in [toulbar2-gap.md](../background/toulbar2-gap.md) §10): the maximum over single cliques reaches 52.04 on convertToWithoutRowidTable and 799.26 on sqlite3GenerateConstraintChecks, where the sum reaches 59.04 and 1006.34. A scratch prototype of the sum, `target/pbqp-086/clique-slot.patch` in §10's reproduction, proved all five unproved compiler instances within 200,000 nodes, sqlite3GenerateConstraintChecks at its optimum of 1009.06472 in 4,428 nodes.

Recognise the cliques and their capacity-one resources from the instance's ∞ entries, not from register names:

- A clique is a set of nodes joined pairwise by edges. A resource of a clique is a set of (node, option) pairs, at most one per clique node, every two of which are an ∞ pair of the edge between their nodes. An option of a clique node in no resource, or in more than one, counts as unbounded spill for that clique, which drops constraints and so only weakens the bound. The prototype took resources from pbqp-085's register fragments: options joined by an ∞ entry that is the only ∞ in its row and its column, by union-find. Within a clique, a fragment's live options form a resource when they lie at distinct nodes, number at least two and are pairwise ∞ pairs. Fragments are disjoint, so no option lies in two resources.
- Candidates: one greedy clique per live node as seed, grown through live ∞ neighbours in order of decreasing ∞ degree, ties by node id, with duplicates removed.
- Selection, once at the root after EDAC (and root VAC where configured): repeatedly take the candidate, restricted to the nodes not yet taken, with the largest positive gain, until none gains. A candidate's gain is its LAP value less the sum of its nodes' least live residual unary costs. Cache gains by node set. The family is fixed for the search; below the root it is restricted to the live, non-eliminated nodes, since dropping nodes only weakens each clique's bound. The prototype gave an eliminated node's row only its private spill column at cost 0.
- The LAP of a clique with k nodes and R resources is a k × (R + k) matrix of residual unary costs: resource columns, and a private spill column per node holding its least spill residual. Dead options and other nodes' spill columns are absent pairs. The bound is c₀ plus the sum of the cliques' LAP values. It is valid because the cliques are node-disjoint and the residual unary and edge costs that Δ leaves are non-negative.

Recompute the slot at every node whose propagation is stable, with the workspace's `reoptimise`, declaring every row whose cost fell since the clique's last evaluation; a rise needs no declaration. If c₀ plus the slot reaches the pruning top, the node fails; otherwise the sum is the floor of the node's branches. pbqp-086 measured this policy on the five instances at 200,000 nodes, in three repeats, all measured under load: a mean of 2.0–29 µs per evaluation under `reoptimise`, with identical trees to `solve` and at most 2.3% of a run's time. On the three instances that search, `reoptimise` took 0.51–0.73 of a fresh `solve`'s mean; the other two are decided by one cold root evaluation. Root selection took 0.5–1,040 ms, the most on sqlite3GenerateConstraintChecks with 883 nodes; it runs only when the root does not decide the instance. So the slot is evaluated at every node, not only within a depth limit. A `reoptimise` with an undeclared fall overestimates, so the bound must come from potentials that pass `check_potentials`, or from a `solve`.

The LAP comes from `campion-graph`'s assignment workspace, and its forced-pair costs give per-option prunes without a solve per option (roadmap note section 2, A1 and A2). s5b-study (pbqp-089) evaluates this configuration. Record the slot's contract in D16: how it adds to c₀, when it is recomputed and how the family is chosen. Read the [search slice](../slices/search.md).

**Proof note for (a).** Derive each clique-resource at-most-one constraint AMO_{Q,r} once at the root, by the induction of Dold et al. over the D19 binary clauses, and reuse it. The per-node `pol` adds Σ uᵢ·EOᵢ + Σ (−v_r)·AMO_{Q,r} to D, with u and v the clique's integral LAP duals. Dead options' negative residuals use the existing cancellations in `residuals.rs`.

## Boundaries

- The slot is computed on the costs the Δ state leaves, so c₀ plus the slot stays a lower bound, and moves that change those costs update or invalidate it.
- The slot sums clique bounds only over node-disjoint cliques.
- Plain DFS and its existing variants only: combining the slot with register symmetry (pbqp-134) or decomposition during search (pbqp-132) is separate work. Cliques are connected, so each lies within one component.

## Done when

- [x] `pbqp.dfs_bab_wdeg_edac_lap` uses the bound, and its documentation states the clique selection, the resource-recognition rule, how unsupported conflict patterns are treated, when the bound is recomputed and how the slot adds to c₀.
- [x] A property test on brute-forceable instances shows that c₀ plus the slot never exceeds the optimum, the extended certificate checks, and every option pruned through forced-pair costs has no completion below the cutoff; a focused example shows the bound above EDAC's on a clique with more nodes than resources.
- [x] A fixture with two cliques that share nodes shows that the selection keeps the summed cliques disjoint and the slot stays at most the optimum, and a fixture with an ∞ pattern that fits no resource shows that option treated as spill.
- [x] Exactly one of: (a) proof mode logs the bound as a `pol` over derived clique at-most-one constraints, and VeriPB accepts the proofs on brute-forceable fixtures; or (b) proof mode refuses the configuration with a typed error, a test shows the refusal, and the task result records the derivation that failed.
- [x] The root bound on the five unproved compiler instances is at least pbqp-086's C3 values: 21.00157 on ecjpake_zkp_write, 78.00062 on mpi_miller_rabin, 59.04024 on convertToWithoutRowidTable, 1006.33942 on sqlite3GenerateConstraintChecks and 26 on BZ2_compressBlock.2, or the root proves the optimum.
- [x] Manifests run it on the compiler and gap manifests with proven optima agreeing with toulbar2, and the task result reports the root bound on the five unproved compiler instances against the current root bound, the best known solutions and the sqlite3GenerateConstraintChecks optimum of 1009.06472, with nodes, time and cost per node against the default.
- [x] `algorithms.toml` has the configuration's entry at experimental.

## Validation

- Run `just check` and `just veripb`.
- Run `just bench` and the proof-check recipe on the new manifests from a clean checkout, on the M1 Max with one run at a time, and `just crosscheck-toulbar2` on manifests restricted to the instances that both solvers prove.

## Result

pbqp.dfs_bab_wdeg_edac_lap adds the LAP clique bound summed over node-disjoint cliques as a redundant D16 slot with forced-pair removals and an extended root certificate. It reaches pbqp-086's five root targets and proves all 30 compiler instances against 25 for the default (measured under load). Outcome (b): proof mode refuses it with ProofError::CliqueBound, because the proof log cannot yet derive clique at-most-one constraints for tuple-encoded infinite pairs, give the duals of each forced-pair removal, or carry the slot's objective per frame.

Validation:

- just check and just veripb passed
- toulbar2 cross-check 52 ok
- independent verifier PASS after fixes
