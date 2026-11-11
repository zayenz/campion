+++
schema_version = 1
id = "scheduling-032"
key = "disjunctive-graph"
area = "scheduling"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["scheduling-031"]
+++
# Add the incremental disjunctive-graph evaluator

## Outcome

An embeddable evaluator in `campion-shop-scheduling` computes heads, tails, the makespan, a critical path and its critical blocks for a full or partial set of machine orders. After a swap of two adjacent operations it updates them without a full recomputation, and it reports a swap that closes a cycle.

## Context

The brief's vallmo boundary names disjunctive-graph evaluation as an embeddable Campion piece: a caller-owned workspace, no allocation per call once warm, deterministic. `tabu-search` takes critical blocks as Nowicki and Smutnicki (1996) define them. `shifting-bottleneck` evaluates partial selections, where machines not yet sequenced contribute only job arcs, and reads heads and tails per machine. Complete orders are checked against the solution checker from `shop-model`. Partial orders are checked against a simple reference computation of heads, tails and makespan, written in the tests and sharing no code with the evaluator. A swap that would close a cycle is rejected and leaves the workspace exactly as it was before the swap.

## Done when

- [ ] On generated instances with random complete orders, the makespan and start times agree with the solution checker's recomputation.
- [ ] On generated instances with random partial orders, heads, tails and makespan agree with the independent reference computation in the tests.
- [ ] After any accepted adjacent swap, the incremental result equals a full recomputation.
- [ ] A swap that would close a cycle is reported as rejected, and afterwards the orders, heads, tails, makespan and critical blocks equal those before the swap.
- [ ] The operations of the critical path are tight and add up to the makespan, and the blocks match a hand-worked fixture.
- [ ] A counting-allocator test shows that a warm workspace evaluates and updates without allocating.

## Validation

- Run `just rust`.
