+++
schema_version = 1
id = "flow-016"
key = "ssp-simplex-comparison"
area = "flow"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["flow-013"]
+++
# Compare SSP and network simplex on the same networks, cold and repeated

## Outcome

SSP and network simplex are timed on the same instances, including a grid family and an adversarial family, both cold and in a repeated cost-GCC-style sequence, against one external reference, and the flow brief records which solver to prefer where.

## Context

The recorded timings cannot choose between the solvers: SSP's 209 ms is on 20,000 nodes and 100,000 arcs (`docs/algorithms/flow-ssp.md:455`), network simplex's 15.94 ms on 1,000 nodes and 100,000 arcs (`docs/algorithms/flow-network-simplex.md:252`). The manifests share only `netgen-20-60-1`; `benchmarks/flow-ssp.toml` adds netgen-2000-10000 and netgen-20000-100000, `benchmarks/flow-network-simplex.toml` netgen-300-30000 and netgen-1000-100000. `campion_flow::generators` has only `Netgen` and `small_network`.

Do:

- Run both solvers on the union of the two manifests' instances.
- Add one grid family in the manner of GRIDGEN and one adversarial supply and capacity family in the manner of GOTO (the brief's benchmark sources) to `campion_flow::generators`, seeded and pinned by sha256 in the manifests as the NETGEN entries are.
- Keep cold solves separate from a repeated sequence in the style of vallmo's cost-GCC: a bipartite variable-value network with costs, then a sequence of value closures (capacity set to zero) and restorations, re-solved by `SspWorkspace::reoptimise` and by `solve_warm`, and cold by both solvers. Do not count saved allocations as saved augmentations.
- Report per instance: augmentations (`SspWorkspace::augmentations`), network simplex pivots only if counting them is cheap, elapsed time, and the checked objective.
- Time OR-Tools' min-cost flow, already used by `benchmarks/crosscheck.py` (`ortools_min_cost`), on the same files as the external reference.

Use Király and Kovács, "Efficient implementations of minimum-cost flow algorithms" (https://arxiv.org/abs/1207.6381), for the comparison design. Run paired timings serially on a quiet machine and keep the runs opt-in, not part of `just check`.

After the results, record in the flow brief which solver suits which workload. Cost scaling (Goldberg-Tarjan with partial augment-relabel) is considered only if large sparse cases defeat both solvers; record that as a brief decision, not a new task.

## Boundaries

- Do not add a third solver.
- Do not change SSP's residual Dijkstra, feasibility phases or the graph circulation split.
- Keep benchmark runs out of the default check.

## Done when

- [x] A grid generator and an adversarial generator exist in `campion_flow::generators` with tests, and their instances are pinned in the flow manifests.
- [x] Both solvers and OR-Tools have timings on the union of the manifests and the two new families, with augmentations and checked objective.
- [x] The repeated closure-and-restoration sequence is timed for SSP `reoptimise`, SSP `solve_warm` and cold solves of both solvers.
- [x] The results are on the flow documentation pages, and the flow brief records the solver choice per workload and the cost-scaling decision.

## Validation

- cargo test -p campion-flow -p campion-bench --locked
- just rust

## Result

Gridgen and Goto generators and four networks shared by both flow manifests; opt-in cold, repeated cost-GCC and OR-Tools timing harnesses. Network simplex beat SSP on all nine networks in all three runs (2 to 25 times); reoptimise was fastest on the repeated sequences (18 to 31 times over cold SSP). The brief records the solver per workload and does not reconsider cost scaling. Measured under load 95 to 332.

Validation:

- just check exited 0 before the documentation corrections
- cargo test -p campion-flow and -p campion-bench flow passed; both manifests ran without contradiction
- Independent verification: every figure recomputed from the raw logs; PASS after documentation corrections
