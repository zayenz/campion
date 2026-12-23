+++
schema_version = 1
id = "pbqp-131"
key = "root-components"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "search"
blocked_by = []
+++
# Solve independent root components under one budget

## Outcome

Exact PBQP solves fix single-option nodes, then split the remaining interaction graph into connected components at the root. They solve the components under one shared time and node budget and compose a global result and lower bound. The solve statistics report how many components there were and how many were proved.

## Context

In the Loom report (summarised in the layout-generator task), the largest case splits into 30 components once its single-option nodes are fixed, and the 3,200-variable case into 10. Today's exact search treats the graph as one problem. The report asks that:

- the constant is counted once;
- components share one budget and report their own outcomes;
- a global incumbent exists once every component has a checked witness;
- global optimality is proved once every component is proved.

Start from exact::solve, exact/portfolio.rs's `run` and search/control.rs's `Control`. Reusing today's stop signal unchanged would stop the whole solve when the first component finishes, so component exhaustion must stay separate from global cancellation. `campion_graph::traversal::components` finds components, and pbqp-070's tree_decomposition.rs already maps PBQP graphs to campion-graph. The shared statistics serialiser in the run record emits only nodes and elapsed time.

This is the root, depth-0 case of decomposition during search (user decision, 2026-11-23; [decomposition-during-search.md](../background/decomposition-during-search.md)). Build the split and composition as one AND-node step that the DDS task then calls at search nodes: it takes the components of a propagated state, orders them fail-first, runs each under a budget and composes status, bounds and witnesses. pbqp-088 measures fragmentation below the root; this task does not depend on it. The second Loom report (2026-11-23) confirms the case: its caller splits GPT-OSS into 30 and Llama into 10 components, and asks for this orchestration upstream. pbqp-122 (open) computes a root bound with its Δ-certificate. Today's `Certificate` describes one instance's nodes and node pairs. If pbqp-122 has landed, build on its result shape. Composed certificates are separate work.

The public entry points also take assumptions (in original node IDs), a discrepancy limit and stopping observers.

How to build it (refined 2026-12-12 after the external review). The first working path is deterministic integer DFS. Split the propagated live graph after single-option nodes are fixed. Validate assumptions against the original instance, project a warm start onto the components and map options back to original IDs. Count c₀, the offset and the fixed terms exactly once, outside the components. Give component i the strict improvement cutoff U − c₀ − Σⱼ≠ᵢ LBⱼ, where U is the global incumbent's cost and LBⱼ the justified bound of component j, and tighten it as siblings finish. A component that fails to beat its cutoff establishes a bound, not infeasibility: `Dfs::finish` (search/dfs.rs, around lines 1494–1510) maps exhaustion without a witness to `Infeasible`, which is correct for an ordinary full search and wrong under a cutoff, so introduce the four local outcomes privately inside campion-pbqp. Share the original deadline and the remaining node allowance. Publish only verified whole assignments, sum justified bounds on interruption, and keep an original-model root certificate only for the bound it proves. If a representation limit is reached, for example a budget that does not fit the cost type, keep the original unsplit path. Proofs, discrepancy limits, f64 and strategies other than DFS keep the unsplit implementation at first. The related idea is AND/OR branch and bound (Marinescu and Dechter 2005, cpkb `2005-marinescu-and-or-branch-and-bound-for-graphical-models`). The most serious regression is reporting infeasibility on a budget cutoff; one tiny disconnected instance with a tight incumbent, a nonzero offset and one stopped component catches it better than many internal queue tests.

## Boundaries

- Instances that take the unsplit path keep their behaviour and node counts.
- No splitting at search nodes: the DDS task applies the AND-node step there.
- Proof mode keeps the unsplit search, with the reason documented. Proof composition is later work.
- f64 solves keep the unsplit path unless the docs show that regrouping the sums keeps D2's f64 rules.
- An instance whose component budgets would leave the cost type's range keeps the unsplit path.

## Done when

- [x] The module docs state how the deadline and summed node allowance are shared, the deterministic component order, how a warm start maps onto components, how assignments are rebuilt with the original node IDs, and how parallel strategies and the portfolio treat components.
- [x] The split and composition are one AND-node step whose interface takes a propagated state's components and a cost budget, and whose docs say what the DDS task must supply at a search node. Components are ordered fail-first: the component holding the node that the configured order picks over the whole graph comes first, then the rest in a documented deterministic order. Every component, the first included, runs under the budget U − c₀ − Σ of the other components' bounds, with c₀ counted once outside the components and the budget tightened as siblings are proved. A component search ends in one of four distinct outcomes: infeasible, optimal with a witness, cutoff (nothing beats the budget, a lower bound that does not claim infeasibility) or interrupted. `Dfs::finish` today reads an exhausted search without an incumbent as infeasible, which is wrong under a budget. The docs define how a component's budget maps to the state's c₀ and cutoff, and that propagation is not component-local (unary projection's `prune_reaching` and `SearchState::propagate`'s whole-state cutoff; [decomposition-during-search.md](../background/decomposition-during-search.md) §3.5).
- [x] Composition reports `Infeasible` if any component is proved infeasible, `Optimal` when all components are proved, `Feasible` only with a complete, checked global assignment, and otherwise `Unknown`. Justified bounds are summed whether or not every component has a witness, and fixed costs and offsets are counted once.
- [x] Assumptions are validated and remapped, including conflicts on fixed nodes. Observer callbacks receive only complete checked assignments and bounds for the original instance, and observer cancellation stops the whole solve. A supplied discrepancy limit keeps the unsplit path unless the docs show its whole-search meaning is kept. A root certificate for the original instance, with the bound it proves, is kept when available; a component-local certificate is never attached to the composed bound.
- [x] A regression test on a tiny disconnected instance with a tight warm-start incumbent, a nonzero offset and one component stopped by its limit reports `Feasible` or `Unknown` with the summed justified bound and never `Infeasible`, in debug and in release builds.
- [x] Tests cover a feasible instance with a global incumbent where one component cannot beat its budget and ends in cutoff, and the composition does not report it infeasible.
- [x] Tests cover disconnected easy components whose total domain product exceeds 2^30, proved optimal; an all-fixed instance; an infeasible component; nonzero offsets; a limit stop with every component witnessed and one before every component has a witness; sequential and deterministic parallel composition; assumptions, including one that conflicts with a fixed node, and an observer that stops the solve; and a property test on small disconnected generated instances that agrees with brute force.
- [x] On unsplit instances, benchmarks/pbqp-gap.toml gives identical node counts for deterministic runs that finish before the limit. Unfinished searches are compared under the same node budget, not by nodes accumulated in a timed run, and timing is measured separately on equal work. The solve statistics give the component and proved counts, and their docs state what the counts mean.
- [x] The task result reports component counts and proved counts on any multi-component corpus or layout instance.

## Validation

- Run `just check`.
- Compare node counts on benchmarks/pbqp-gap.toml before and after the change.

## Result

A depth-first PBQP search whose propagated root splits into independent components now solves them one after another under one shared budget, or in parallel when Inputs::threads is above 1, with one undone state per thread. exact::Solved carries the component counts; run records, the CLI and the bindings do not.

Validation:

- independent verifier PASS after one correction: parallel composition forks the state once per thread instead of once per component (18.5 GB down to about 55 MB on 3,000 components)
- just rust on ff7084a2: 4,443 tests passed
- clippy for pbqp, cli, bench and facade, root component tests and registry test on a67dec08: passed
