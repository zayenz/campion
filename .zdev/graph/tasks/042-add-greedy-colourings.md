+++
schema_version = 1
id = "graph-042"
key = "greedy-colouring"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-041"]
+++
# Add greedy colourings

## Outcome

`campion graph colouring` colours a graph by DSATUR, largest-first, smallest-last or RLF, and reports a greedy clique as a lower bound.

## Context

Stage G9 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Smallest-last is the degeneracy order from `degeneracy`, and DSATUR and RLF keep saturation or degree buckets, so reuse its bucket queue. Ties break by node id. The brief registers one solver, `graph.dsatur` ("Registered algorithms" in the Classical toolbox): it is the command's default, and `--algorithm` selects the other three, which are building-block modes covered by tests but not measured by a manifest. A heuristic result is checkable through a proper-colouring checker and a greedy clique: the adapter reports `Feasible` with the clique size as `lower_bound`, or `Optimal` when the colour count meets it. Recorded cost is the number of colours. Self-loops are inert, so a node is never its own neighbour. The clique area uses greedy colouring for its initial bound. Reads `p edge`. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost", "Solver ids" and "Command line" from the [brief](../brief.md). `benchmarks/crosscheck.py` raises on a manifest whose solver it has no case for, so add a case: colour counts depend on tie-breaking, so the case checks the returned colouring with NetworkX (proper, at most maximum degree + 1 colours) rather than comparing counts with `greedy_color`.

## Done when

- [x] A checker refuses an improper colouring, a wrong colour count and a clique that is not a clique.
- [x] Every algorithm returns a proper colouring with at most maximum degree + 1 colours on generated graphs, and smallest-last uses at most degeneracy + 1.
- [x] DSATUR colours every bipartite graph with at most two colours.
- [x] On small generated graphs, no colour count is below a brute-force chromatic number and no clique bound above it.
- [x] A property test shows that permuting the input edges leaves each algorithm's colouring unchanged.
- [x] `campion graph colouring` works on a `p edge` file, with `--algorithm` selecting each heuristic. An adapter, a command, a manifest of its own, a documentation page and a `benchmarks/crosscheck.py` case exist.
- [x] Manifest `known.optimum` values are proven: from the brute-force oracle, from a published chromatic number, or where the greedy clique meets the colour count; a heuristic's own colour count is never recorded as an optimum.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/graph-dsatur.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
- Run `just crosscheck`.

## Result

Add vertex colouring: colouring checker, DSATUR, largest-first, smallest-last and RLF heuristics with a greedy clique lower bound, BucketQueue::remove, a brute-force chromatic number oracle, the graph.dsatur adapter and CLI command, the graph-dsatur benchmark manifest with proven optima, its algorithm page and a NetworkX crosscheck case.

Validation:

- just rust: pass (colouring, runner, CLI and manifest tests)
- just bench benchmarks/graph-dsatur.toml: all three instances optimal
- just crosscheck: 0 mismatches
- git diff --check: clean
