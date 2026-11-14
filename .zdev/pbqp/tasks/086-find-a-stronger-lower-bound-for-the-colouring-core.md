+++
schema_version = 1
id = "pbqp-086"
key = "colour-bound-question"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
slice = "search"
blocked_by = ["pbqp-053"]
+++
# Find a stronger lower bound for the colouring core

## Outcome

A lower bound that raises the root bound on the five unproved compiler instances is identified with prototype evidence, with how it fits the shared Δ state of D16 and its proof step, and recorded in the brief with a proposed implementation task or a user decision.

## Context

pbqp-045 found that on the five unproved compiler instances every configuration ends at the root bound, which FDAC and EDAC do not raise (for example 151 against a best of 1060.5 on sqlite3GenerateConstraintChecks), because soft consistencies cannot raise the bound on a colouring core ([toulbar2-gap.md](../background/toulbar2-gap.md) §5; `brief.md` question 15). Candidates include clique-based bounds on the interference graph (at least k − R of a k-clique must take a non-register option when R registers remain), clique cuts in the style of de Givry and Katsirelos (CP 2017) as toulbar2 implements them, and VAC (vac-root; use its prototype or toulbar2's VAC if it has not landed). D16 makes every bound read and write the same Δ state with the certificate as that state; a bound outside it needs a brief decision. Cutting planes can derive clique at-most-one constraints, which bears on the proof step ([primal-and-proofs.md](../background/primal-and-proofs.md)). The task ends either with a proposed implementation task or with an evidenced decision not to implement. Completing it never counts as the implementation: before marking it complete, the coordinator imports the accepted follow-up and adds it as a blocker of s5b-study. Read the [search slice](../slices/search.md). For the proof steps of a colouring bound, read `cpkb:2026-katsirelos-end-to-end-certified-graph-colouring` (certified colouring with VeriPB), which the review of 2026-11-14 found uncited here.

## Boundaries

- Investigation: a prototype may stay out of the tree, and the record says how to reproduce it.
- A bound that needs a change to D16 or to the pairwise-only boundary goes to the user as a decision.

## Done when

- [ ] Root bounds of at least two candidates are measured on the five unproved compiler instances against the current root bound and the best known solutions, with their cost per node.
- [ ] `brief.md` question 15 records the chosen bound, how it relates to the Δ state and its proof step, and the task result proposes the implementation task or states the decision the user must make.

## Validation

- Run `git diff --check` and `zdev check pbqp --format json`.
