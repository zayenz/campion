+++
schema_version = 1
id = "graph-088"
key = "treewidth-lower-bounds"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-041", "graph-044"]
+++
# Add the minor-min-width treewidth lower bound

## Outcome

A library function gives the minor-min-width lower bound on treewidth with a certificate that a checker replays. A measurement on PACE treewidth graphs decides whether the min-fill and min-degree adapters compute it by default.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). The external review of 2026-12-12 named this the next independent bound in the area. The degeneracy half of the original task already exists: `GreedyElimination` (`crates/campion-graph/src/runner/parameters.rs:169`) reports the degeneracy from `degeneracy::core_decomposition` as `lower_bound`, so only minor-min-width remains.

Minor-min-width repeatedly picks a node of minimum degree, contracts it into its neighbour of least degree, and keeps the largest minimum degree seen; that value is at most the treewidth of the minor and so of the graph. Build it on `EliminationGraph` (`crates/campion-graph/src/elimination_graph.rs`) if it can contract, or on a small extension of it. Record the contraction sequence and the step at which the largest minimum degree occurred. The certificate is that sequence: a checker that shares no code with the search replays the contractions on the input graph and confirms that the recorded minor has the claimed minimum degree.

The bound is useful only if it is cheap beside the heuristic whose gap it reports. Compare it with degeneracy on PACE 2017 treewidth graphs with known widths, read through the existing PACE `.gr` reader. Fetch them into the bench cache as `benchmarks/graph-triangles-public.toml` fetches SNAP files; never commit them. Time minor-min-width separately from min-fill. If it costs more than min-fill on those graphs, the adapters keep degeneracy by default and minor-min-width stays a library function; otherwise the adapters report the larger of the two bounds. Exact treewidth stays excluded ("Algorithm set" in the brief). It is a building block, with no registry entry, command or manifest of its own ("Registered or not" in the brief's [Classical toolbox](../brief.md#classical-toolbox-2026-11-11)).

## Boundaries

- Do not change the min-fill or min-degree heuristics or their widths.
- Do not add exact treewidth.

## Done when

- [x] The minor-min-width bound is never above a brute-force treewidth (`campion_graph::brute_force::treewidth`) on small generated graphs and equals k on k-trees.
- [x] A checker replays a returned contraction sequence and confirms the bound, and refuses a sequence that contracts a non-edge or claims a larger minimum degree.
- [x] `docs/algorithms/graph-tree-decomposition.md` states, for the PACE graphs measured, the degeneracy and minor-min-width bounds, the known widths, and the time of each bound beside min-fill's, with the commit.
- [x] The adapters follow the measured decision: they report the larger bound only if minor-min-width costs less than min-fill there; their manifests still run without contradiction.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/graph-min-fill.toml`; a dirty-checkout warning is expected here.

## Result

Added the minor-min-width treewidth lower bound with a contraction-sequence certificate and an independent checker; measured it against degeneracy and min-fill on six PACE 2017 graphs, where it was cheaper than min-fill, so the min-fill and min-degree adapters now report the larger of the two bounds.

Validation:

- just rust exited 0 (fmt, clippy, tests, docs)
- just bench benchmarks/graph-min-fill.toml exited 0, all instances optimal, no contradictions (expected dirty-checkout warning)
- campion-bench on benchmarks/graph-min-fill-pace.toml: ex044 and ex135 optimal, others feasible, bounds 6, 6, 7, 20, 20, 87, no contradictions
