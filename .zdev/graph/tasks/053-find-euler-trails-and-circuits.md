+++
schema_version = 1
id = "graph-053"
key = "euler"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Find Euler trails and circuits

## Outcome

`campion graph euler` returns an Euler circuit or trail of an undirected or directed graph, or an obstruction showing that none exists.

## Context

Stage G10 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Iterative Hierholzer over edge ids, so parallel edges are used separately. The reader dispatches on the problem line, so a `p edge` file is solved undirected and a `p sp` file directed, with weights ignored. Self-loops are inert elsewhere ("Representation" in the brief), but an Euler trail must use every edge, so here a self-loop is traversed; document this exception on the page. The obstruction is the odd-degree nodes beyond two, the in/out imbalance, or two nodes with edges in different weakly connected components. A circuit is returned when one exists; otherwise the trail starts at the forced odd or surplus node. Recorded cost is the number of edges in the trail; a graph with no trail is `Infeasible` with the obstruction as the library witness, so manifest instances have a trail. Solver id `graph.euler`. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost", "Solver ids" and "Command line" from the [brief](../brief.md). `benchmarks/crosscheck.py` raises on a manifest whose solver it has no case for, so add a case: NetworkX's `has_eulerian_path` and `eulerian_path` give the reference.

## Done when

- [x] An independent checker confirms that a trail uses each edge exactly once and is joined end to end, and that an obstruction rules out every trail, and it refuses deliberately wrong ones.
- [x] Existence agrees with a brute-force oracle over edge orders on small generated graphs and digraphs with parallel edges and self-loops.
- [x] A cycle of a million nodes runs without overflowing the stack.
- [x] A property test shows that permuting the input edges leaves existence and whether the result is a circuit unchanged.
- [x] `campion graph euler` works on a `p edge` and on a `p sp` file. An adapter, a command, a manifest of its own, a documentation page and a `benchmarks/crosscheck.py` case exist.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/graph-euler.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
- Run `just crosscheck`.

## Result

Find Euler trails and circuits with an iterative Hierholzer solver, an independent checker, a brute-force oracle, the campion graph euler command, a benchmark manifest and an experimental algorithms.toml entry

Validation:

- just rust passed: fmt, clippy -D warnings on both feature sets, workspace tests and docs
- just bench benchmarks/graph-euler.toml: all 4 instances optimal, no contradiction
- just crosscheck passed with 0 mismatches, including 16 graph-euler checks
