+++
schema_version = 1
id = "graph-072"
key = "planarity"
area = "graph"
status = "done"
complexity = "advanced"
afk = true
priority = "low"
blocked_by = ["graph-037"]
+++
# Test planarity with an embedding or a Kuratowski witness

Unparked by the user on 2026-12-29 (graph-101): the classical toolbox wants a planarity test without waiting for a caller.

## Outcome

`campion graph planarity` decides whether a graph is planar, returning a combinatorial embedding or a Kuratowski subdivision.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Use the left-right planarity test (de Fraysseix-Rosenstiehl, in Brandes' formulation) on the visitor from `dfs-events`. The embedding is a rotation system, checked by tracing faces and Euler's formula per component; the witness is a subdivision of K5 or K3,3, checked as such. The left-right test does not yield the subdivision directly; extracting it by deleting each edge in turn and re-testing, as NetworkX does, is acceptable, and the documentation states its cost. Parallel edges and self-loops do not affect planarity; document how the embedding places them. Recorded cost is the face count of a planar graph; a non-planar graph is `Infeasible` with the witness, so manifest instances are planar. Solver id `graph.planarity`. Add its registry entry at experimental when it lands (AGENTS.md); graph-102 promotes it to preview, and graph-103 and graph-104 bind it. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. Apply "Benchmarks", "Recorded cost", "Solver ids" and "Command line" from the [brief](../brief.md). `benchmarks/crosscheck.py` raises on a manifest whose solver it has no case for, so add a case: NetworkX's `check_planarity` gives the reference.

## Done when

- [x] An independent checker confirms an embedding by Euler's formula and a Kuratowski subdivision by its structure, and refuses deliberately wrong ones.
- [x] The verdict agrees with a brute-force oracle on small generated graphs, and grids, trees and K5 or K3,3 subdivisions get the expected verdicts.
- [x] A path of a million nodes runs without overflowing the stack.
- [x] A property test shows that permuting the input edges leaves the verdict unchanged.
- [x] `campion graph planarity` works on a `p edge` file. An adapter, a command, a manifest of its own, a documentation page and a `benchmarks/crosscheck.py` case exist.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/graph-planarity.toml`; a dirty-checkout warning is expected here.
- Run `just crosscheck`.

## Result

graph.planarity tests planarity by the left-right algorithm without recursion. A planar graph gets an embedding with its face count and any other a K5 or K3,3 subdivision, kept in the run record's evidence; separate checkers verify both.

Validation:

- Independent review: 18,000 random graphs agreed with NetworkX and 89,652 claims with a separate checker; its one required correction, the documented contract for evidence payloads, was made as the reviewer specified
- just rust exit 0 on the reviewed head, 4,680 tests
- After the rebase and the documentation correction: workspace clippy, docs with -D warnings, campion-graph and campion-runner tests
- just bench benchmarks/graph-planarity.toml exit 0; planarity crosscheck 0 mismatches
