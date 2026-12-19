+++
schema_version = 1
id = "path-search-022"
key = "path-search-witnesses-and-ch-check"
area = "path-search"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = []
+++
# Check point-to-point answers on the instance with a potential or an unreachable set

## Outcome

`single_source::Instance<'_, i64>` has one checker for a point-to-point answer (source, target, claimed distance and path) that verifies a supplied potential or unreachable set in one linear scan, without a priority queue or a rerun of Dijkstra. `AStarWorkspace` and `BidirectionalWorkspace` can produce that evidence on request after a query.

## Context

`contraction_hierarchy::check_query` (`crates/campion-path-search/src/contraction_hierarchy/check.rs`) is a free function that reruns `dijkstra::shortest_paths` and compares distances. The A* and bidirectional module docs (`astar.rs`, `bidirectional.rs`) use it as their check, and `docs/conventions.md` lists all three workspaces as gaps: no optimality or unreachability witness, and a free check function. The external review of 2026-12-12 (section 4A) proposed the evidence below and split the contraction hierarchy into its own task, because an upward search's labels do not bound every original arc.

The checker, on an `Instance<'_, i64>` (directed or undirected), for target t and source s:

- A finite answer D: the path's edge ids exist, have finite weight, are usable in order from s (`Network::head_leaving`), visit no node twice (as `check_query` requires today), end at t, and their weights sum to D. The evidence is a potential p, one value per node, with p(t) − p(s) = D and p(v) − p(u) ≤ w(u, v) for every arc of finite weight, both orientations of an undirected edge. These inequalities telescope along any path, so no s–t path is shorter. Compute differences in `i128` so that no potential value can overflow the check. s = t needs D = 0 and an empty path.
- Unreachable: the evidence is a node set that contains s, excludes t, and has no arc of finite weight leaving it (either orientation for an undirected edge). The path must be empty.

Evidence the workspaces produce, after a finished query, through an opt-in method that writes into caller-owned buffers:

- **A\*.** The search is Dijkstra on reduced weights w(u, v) − h(u) + h(v), which consistency makes non-negative. Let D′ be the target's reduced distance. Give each settled node min(its reduced distance, D′) and every other node D′; that is a feasible potential for the reduced weights. Undo the shift with p(v) = q(v) − h(v). Then p(t) − p(s) = D for any consistent h; the shift must not assume h(t) = 0 (the heuristic only has to lie in [0, 2⁶² − 1], `astar.rs:31–45`). For an unreachable target, the settled set is the evidence.
- **Bidirectional.** The query stops when the two frontier minima mf and mb add up to at least the best sum D (`bidirectional.rs:36–43`). Choose a, b ≥ 0 with a ≤ mf, b ≤ mb and a + b = D; an exhausted side counts as an infinite minimum. Set p(v) = df(v) where the forward distance is below a, p(v) = D − db(v) where the backward distance is below b, and p(v) = a elsewhere. The two strict interiors cannot overlap on an optimal answer, and across them the arc inequality follows from the absence of a shorter s–t path. This derivation is the review's proposal, not yet proved in the code: write the proof into the module docs and test it, especially with zero weights and with one side exhausted. For an unreachable target, use the forward settled set if the forward side ran out, or the complement of the backward settled set if the backward side ran out.

The workspaces' existing allocation tests (`tests/point_to_point_allocation.rs`) must keep passing: queries stay allocation-free once warm, and only the opt-in evidence call writes O(n) values. Follow the "Checks" rule in `docs/conventions.md`: checks are methods on the model.

## Boundaries

- Contraction hierarchy evidence is a separate task. Leave `contraction_hierarchy::check_query` in place as the hierarchy's Dijkstra cross-check; point the A* and bidirectional docs and tests at the new checker.
- Keep `query`, `distance` and `path` signatures and behaviour, the CLI and the bindings unchanged.
- The checker never runs a search and never trusts the workspace that produced the evidence.

## Done when

- [x] `Instance<'_, i64>` has a documented check method for a point-to-point answer that accepts a potential for a finite distance and a node set for an unreachable target, as the Context defines, in O(n + m) time with `i128` differences, covering directed and undirected graphs and s = t.
- [x] `AStarWorkspace` and `BidirectionalWorkspace` each have an opt-in method that writes the evidence for their last query, and their module docs prove why it satisfies the checker, including the A* shift with a non-zero h(t) and the bidirectional choice of a and b.
- [x] Tests pass the evidence from both workspaces through the checker on generated graphs, including zero weights, a non-zero h(t), an exhausted backward side and an exhausted forward side, undirected graphs and s = t; and the checker refuses a tampered distance, path, potential and unreachable set.
- [x] The allocation tests still show warm queries allocate nothing.
- [x] `docs/conventions.md` lists the potential and the unreachable set for `AStarWorkspace` and `BidirectionalWorkspace`, and keeps the contraction hierarchy row as a Dijkstra cross-check.

## Validation

- Run `cargo test -p campion-path-search --locked`.
- Run `just check`.

## Result

single_source::Instance<'_, i64>::check_point_to_point confirms a point-to-point answer in one O(n + m) i128 pass against a potential (finite distance) or an unreachable set (None), for directed and undirected graphs and s = t. AStarWorkspace::write_evidence and BidirectionalWorkspace::write_evidence write that evidence on request from the state the query leaves, with proofs in their module docs (A* cap D + h(t) - h(v) for non-zero h(t); bidirectional a = min(m_f, D), b = D - a). Warm evidence writes allocate nothing; conventions.md lists the potential and the unreachable set; contraction_hierarchy::check_query is unchanged.

Validation:

- cargo test/clippy/doc -p campion-path-search; fmt; just rust (implementer); git diff --check; verifier stress run of 1,539,155 queries through the checker; independent verifier PASS.
