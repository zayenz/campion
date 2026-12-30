+++
schema_version = 1
id = "pbqp-143"
key = "lap-root-components"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "high"
slice = "search"
blocked_by = ["pbqp-090"]
+++
# Split LAP solves into the root's independent components

## Outcome

A solve under `pbqp.dfs_bab_wdeg_edac_lap` whose stable root falls apart searches the independent components on their own, as `pbqp.dfs_bab_wdeg_edac` does, so the default on integer costs keeps the root split.

## Context

pbqp-131 gave `pbqp.dfs_bab_wdeg_edac` the root split; its rules are under "Components" in `crates/campion-pbqp/src/exact.rs` and its AND-node step is `search/components.rs`. Solves with the LAP clique bound (pbqp-100) search the instance as a whole, so pbqp-090, which makes LAP the default on i64 and i128, takes the split away from solves that name no algorithm. An outside layout report has roots with 10 and 30 components (pbqp-131). A clique is connected, so each clique of the slot lies within one component (pbqp-100, Boundaries). Each component search may therefore count only the clique gains of its own component, on top of its own part of c₀, and the root's bound adds the gains of all of them. Settle how a component's budget, floor, forced-pair removals and slot residuals behave while the other components are unsearched, searched or fixed at their optimum, and what each thread's copy of the root holds when `Inputs::threads` is above 1. Where a combination cannot be split soundly, keep the whole search and say so. Coordinator's follow-up from pbqp-090, within the brief's rule that a DFS solve splits its root (D17, Independent components).

## Boundaries

- Root split only: LAP accepts decomposition during search (`dds`), which then has no effect below the root.
- No new id. Solves whose root does not fall apart keep their node counts.
- Proof mode and the solves that pbqp-131 leaves unsplit stay as they are.

## Done when

- [ ] Property tests on disconnected instances with cliques, ∞ entries, assumptions, warm starts and node limits show that LAP's status, optimum and interrupted lower bounds agree with brute force, on one thread and on more.
- [ ] A test on a disjoint union of instances that each need search shows that LAP's node count grows with the sum over the components, not with their product, and that `Solved::components` reports them.
- [ ] The compiler, pairwise and layout manifests give the same optima as before, with the same node counts on every instance whose root does not fall apart; the task result lists the instances whose root does, with node counts before and after.
- [ ] The module documentation, the algorithm page, the exact-techniques page and `brief.md` no longer say that LAP searches the instance as a whole, and state any combination that still does.

## Validation

- Run `just check`.
- Run `just bench` on the compiler, gap and layout manifests from a clean checkout and compare node counts with the commit before the change.
