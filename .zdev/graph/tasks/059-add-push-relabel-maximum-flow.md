+++
schema_version = 1
id = "graph-059"
key = "push-relabel"
area = "graph"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = []
+++
# Add push-relabel maximum flow

## Outcome

Push-relabel maximum flow, highest-label or FIFO, with gap and global relabelling, is reached as `campion graph max-flow --algorithm push-relabel` and agrees with Dinic.

## Context

Stage G11 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Follow hi_pr, which arXiv 1507.01926 found clearly superior on DIMACS instances: highest-label selection by default and FIFO as a `--fifo` mode flag ("Modes" in the brief), the gap heuristic and periodic global relabelling by reverse BFS, and two phases, a preflow giving the minimum cut and then its conversion to a flow. It is a flow algorithm, so it has a workspace that allocates nothing per call once warm ("Workspaces" in the brief). Share the instance, outcome and certificate types of `crates/campion-graph/src/flow.rs` so the existing flow and cut checker applies unchanged, and treat infinite capacities as Dinic does. `--algorithm` on `max-flow` defaults to Dinic. Preview's cross-check is Dinic. `hao-orlin` builds on the internals. Reads `p max`. Solver id `graph.push_relabel`. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost", "Solver ids" and "Command line" from the [brief](../brief.md). `benchmarks/crosscheck.py` raises on a manifest whose solver it has no case for, so add a case: reuse its `max_flow` reference.

## Done when

- [x] With both selection rules, the flow value equals Dinic's and the existing flow and cut checker accepts every result, on generated networks with infinite capacities and parallel arcs.
- [x] The workspace repeats a solve without allocating, shown by a test with a counting allocator.
- [x] A property test shows that permuting the input edges leaves the flow value unchanged.
- [x] `campion graph max-flow --algorithm push-relabel` works on a `p max` file, with and without `--fifo`. An adapter, a command, a manifest of its own, a documentation page and a `benchmarks/crosscheck.py` case exist.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/graph-push-relabel.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
- Run `just crosscheck`.

## Result

Add the push-relabel maximum flow solver (highest-label and FIFO selection, gap heuristic, global relabelling, two-phase flow return) reusing the shared flow checker, with CLI --algorithm push-relabel [--fifo], runner adapter, benchmark, docs, crosscheck case and an experimental algorithms.toml entry

Validation:

- just rust passes (fmt, clippy, cargo test --workspace, clustering-feature clippy and tests, cargo doc -D warnings)
- just bench benchmarks/graph-push-relabel.toml exits 0 with all entries at known optimum
- just crosscheck exits 0 with 0 mismatches against NetworkX
- git diff --check clean
