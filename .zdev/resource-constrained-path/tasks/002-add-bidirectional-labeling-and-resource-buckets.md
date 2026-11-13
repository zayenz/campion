+++
schema_version = 1
id = "resource-constrained-path-002"
key = "smarter"
area = "resource-constrained-path"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["resource-constrained-path-001"]
+++
# Add bidirectional labeling and resource buckets

## Outcome

The same ESPPRC model has stronger exact algorithms using bidirectional labeling and resource-bucket screening.

## Context

Build on the simple solver and checker from the preceding task. Read the implementation references and literature context in brief.md, then inspect ESPPRC and cspy labeling/joining code and the bucket-labeling paper. Keep signed pricing costs distinct from nonnegative-cost pathfinding algorithms. The baseline remains available for users and correctness comparisons.

## Boundaries

- Preserve the initial model, solution checker and status semantics.
- No SRI pricing, time windows, parallel execution or performance target is required.

## Done when

- [ ] A bidirectional labeling solver joins forward/backward labels only when their resource usage and visited vertices form a feasible elementary path, including correct treatment of the meeting vertex or connecting arc.
- [ ] Resource buckets reduce candidate dominance/extension or joining comparisons while retaining exact checks; document the implemented screening rules and why they are sound under the model assumptions.
- [ ] The simple and stronger algorithms remain separately callable, with bucket screening switchable for comparison, and expose useful label/dominance/join counters for the later benchmark.
- [ ] Completed results agree with the simple solver and independent oracle on the brief's focused cases; returned paths pass the checker and limit handling remains explicit.
- [ ] Document the stronger algorithms, their assumptions and the papers/implementations used.

## Validation

- Run just check.
- Run the shared oracle comparisons for the simple solver, bidirectional solver and bucket-enabled variant.
