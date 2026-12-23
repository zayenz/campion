+++
schema_version = 1
id = "scheduling-032"
key = "disjunctive-graph"
area = "scheduling"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["scheduling-031"]
+++
# Add the disjunctive-graph evaluator

## Outcome

An embeddable evaluator in `campion-shop-scheduling` computes heads, tails, the makespan, a critical path and its critical blocks for a full or partial set of machine orders by a whole-graph recomputation. It applies a swap of two adjacent operations by recomputing, and it rejects a swap that closes a cycle, leaving the previous result intact.

## Context

The brief's vallmo boundary names disjunctive-graph evaluation as an embeddable Campion piece: a caller-owned workspace, no allocation per call once warm, deterministic. This task builds the whole-graph recomputation, which is the correctness reference and the performance baseline. Updating only the dirty forward and backward cones after an adjacent swap is left to `tabu-search` (`scheduling-039`), which adds it only if its N5 measurements show the recomputation dominates; keep the swap entry point so that the update can replace the recomputation behind it.

`tabu-search` takes critical blocks as Nowicki and Smutnicki (1996) define them. `shifting-bottleneck` evaluates partial selections, where machines not yet sequenced contribute only job arcs, and reads heads and tails per machine. Complete orders are checked against the solution checker from `shop-model` (`scheduling-031`), which shares no code with the evaluator. Partial orders are checked against a simple reference computation of heads, tails and makespan, written in the tests and sharing no code with the evaluator.

## Done when

- [x] On generated instances with random complete orders, the makespan and start times agree with the solution checker's recomputation.
- [x] On generated instances with random partial orders, heads, tails and makespan agree with the independent reference computation in the tests.
- [x] After any accepted adjacent swap, the result equals an evaluation of the swapped orders from scratch.
- [x] A swap that would close a cycle is reported as rejected, and afterwards the orders, heads, tails, makespan and critical blocks equal those before the swap.
- [x] The operations of the critical path are tight and add up to the makespan, and the blocks match a hand-worked fixture.
- [x] A counting-allocator test shows that a warm workspace evaluates and swaps without allocating.

## Validation

- Run `just rust`.

## Result

DisjunctiveGraph evaluates complete or partial machine orders of flow and job shops (heads, tails, makespan, a critical path and its blocks), swaps adjacent operations, and rejects a swap that closes a cycle without changing the result.

Validation:

- just rust passed before the rebase; the crate's tests, clippy and docs passed after it
- Independent verifier: PASS, with 30,000 random shops and about 420,000 swaps agreeing with a separate oracle
