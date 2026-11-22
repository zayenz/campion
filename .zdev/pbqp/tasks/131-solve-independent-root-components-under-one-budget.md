+++
schema_version = 1
id = "pbqp-131"
key = "root-components"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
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

This is a one-time split at the root. pbqp-088 measures whether reductions fragment the graph further below the root and decides on S5b's component decomposition; this task does not depend on that decision. pbqp-122 (open) computes a root bound with its Δ-certificate. Today's `Certificate` describes one instance's nodes and node pairs. If pbqp-122 has landed, build on its result shape. Composed certificates are separate work.

The public entry points also take assumptions (in original node IDs), a discrepancy limit and stopping observers.

## Boundaries

- Instances that take the unsplit path keep their behaviour and node counts.
- No splitting during search: that stays with pbqp-088.
- Proof mode keeps the unsplit search, with the reason documented. Proof composition is later work.
- f64 solves keep the unsplit path unless the docs show that regrouping the sums keeps D2's f64 rules.

## Done when

- [ ] The module docs state how the deadline and summed node allowance are shared, the deterministic component order, how a warm start maps onto components, how assignments are rebuilt with the original node IDs, and how parallel strategies and the portfolio treat components.
- [ ] Composition reports `Infeasible` if any component is proved infeasible, `Optimal` when all components are proved, `Feasible` only with a complete, checked global assignment, and otherwise `Unknown`. Justified bounds are summed whether or not every component has a witness, and fixed costs and offsets are counted once.
- [ ] Assumptions are validated and remapped, including conflicts on fixed nodes. Observer callbacks receive only complete checked assignments and bounds for the original instance, and observer cancellation stops the whole solve. A supplied discrepancy limit keeps the unsplit path unless the docs show its whole-search meaning is kept. A root certificate for the original instance, with the bound it proves, is kept when available; a component-local certificate is never attached to the composed bound.
- [ ] Tests cover disconnected easy components whose total domain product exceeds 2^30, proved optimal; an all-fixed instance; an infeasible component; nonzero offsets; a limit stop with every component witnessed and one before every component has a witness; sequential and deterministic parallel composition; assumptions, including one that conflicts with a fixed node, and an observer that stops the solve; and a property test on small disconnected generated instances that agrees with brute force.
- [ ] On unsplit instances, benchmarks/pbqp-gap.toml gives identical node counts for deterministic runs that finish before the limit. Unfinished searches are compared under the same node budget, not by nodes accumulated in a timed run, and timing is measured separately on equal work. The solve statistics give the component and proved counts, and their docs state what the counts mean.
- [ ] The task result reports component counts and proved counts on any multi-component corpus or layout instance.

## Validation

- Run `just check`.
- Compare node counts on benchmarks/pbqp-gap.toml before and after the change.
