+++
schema_version = 1
id = "pbqp-070"
key = "elim-order"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
slice = "primal"
blocked_by = ["pbqp-068", "graph-044"]
+++
# Apply campion-graph's min-fill tree decomposition to the PBQP interaction graph

## Outcome

campion-pbqp builds the interaction graph of an instance as a campion-graph graph, obtains a min-fill elimination order and its tree decomposition from campion-graph, and gives LNS, CABS and bucket elimination the order, the bags and the width.

## Context

D10 in `brief.md` settles that S4's elimination order and tree decomposition are an ordinary `campion-graph` algorithm, which PBQP calls on its interaction graph. Since the 2026-11-11 roadmap the graph area builds that algorithm (graph-044 (`tree-decomposition`), stage G9 in `.zdev/graph/brief.md`, "Classical toolbox", which also notes this task). This task is only the PBQP side: map nodes and edges of the (possibly reduced) instance to a campion-graph graph, call the graph area's min-fill order and tree decomposition, and map bags back to PBQP nodes. LNS neighbourhoods (pbqp-074) use its clusters, CABS (pbqp-087) can use the order, and bucket elimination uses the width. Read the [primal slice](../slices/primal.md).

## Boundaries

- No PBQP types in campion-graph, and no second elimination-order implementation in campion-pbqp.
- Binding exposure is not part of this task.

## Done when

- [ ] campion-pbqp returns the elimination order, the bags as PBQP node sets and the width for an instance, and the graph area's tree-decomposition validator accepts the decomposition on generated instances and small corpus fixtures.
- [ ] Mapping is deterministic: the same instance gives the same order and bags, and an instance with no edges gives singleton bags of width 0.
- [ ] The task result records the min-fill width of each instance in the gap and compiler manifests, for use by LNS and bucket elimination.

## Validation

- Run `just rust`.
