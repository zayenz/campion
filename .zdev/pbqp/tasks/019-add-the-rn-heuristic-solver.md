+++
schema_version = 1
id = "pbqp-019"
key = "rn-heuristic"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "core"
blocked_by = ["pbqp-018"]
+++
# Add the RN heuristic solver

## Outcome

A heuristic solve reduces the instance, makes early- or late-decision RN choices with a pluggable node selection rule, backpropagates and returns a `campion_core::Report`.

## Context

See RN, early and late decision in the Terms and D10 in `.zdev/pbqp/brief.md`, and the RN and backpropagation notes in [the reference implementations](../background/reference-implementations.md). Provide three selection rules behind one trait (D5). The LLVM rule is faithful to LLVM: it first prefers conservatively allocatable nodes, using the worst-row and unsafe summaries from the matrix-metadata task, then compares spill cost (option 0's unary cost) and degree lexicographically, as LLVM's `SpillCostComparator` does despite its comment. The ratio rule uses spill cost divided by degree, without the conservatively-allocatable preference, and the max-degree rule picks the node of largest degree. Late decision disconnects the node and chooses during backpropagation. Early decision chooses the option a minimising cᵢ(a) + Σⱼ min_b(Cᵢⱼ(a,b) + cⱼ(b)) and applies it through kernel operations. Three configurations are named for later tasks: late decision with LLVM's rule (`pbqp.rn_llvm`, the S1 baseline), early decision with LLVM's rule (`pbqp.rn_early_llvm`) and early decision with the ratio rule (`pbqp.rn_early_ratio`). The max-degree rule stays available as a plug-in. Expose the rules so search can later use them as variable orderings.

## Boundaries

- Keep the heuristic deterministic for a given configuration (D18).
- Do not add runner adapters or manifests; the promote-heuristic task adds them.

## Done when

- [x] Every solution the heuristic returns passes the checker, and its reported cost equals the checker's cost.
- [x] On instances that reductions solve without RN, the result is `Optimal` and matches brute force, and an instance that reductions alone prove infinite reports `Infeasible`.
- [x] A heuristic that reaches an infinite-cost assignment after an RN step reports `Unknown`, never an infinite-cost solution.
- [x] Each named configuration and the max-degree rule are selectable, and two runs with the same configuration give identical results.
- [x] Unit tests check the LLVM rule's choice on hand-built graphs where conservative allocatability and spill cost disagree, and where two nodes have equal spill cost and different degrees.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Added heuristic::solve, RN with late or early decision and LLVM, ratio or max-degree node selection, run after exact reductions, with backpropagation; status is Unknown after any RN step and never reports an infinite-cost solution.

Validation:

- just check
- just msrv
- independent verification pass (codex gpt-6.1-sol, focused recheck after three corrections)
