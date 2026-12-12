+++
schema_version = 1
id = "graph-072"
key = "planarity"
area = "graph"
status = "open"
complexity = "advanced"
afk = true
priority = "low"
blocked_by = ["graph-037", "graph-101"]
+++
# Test planarity with an embedding or a Kuratowski witness

Parked: no caller or benchmark needs planarity, and the external review of 2026-12-12 cut G12 to the results with a use. Reconsider when a caller, workload or benchmark needs a planarity test or embedding.

## Outcome

`campion graph planarity` decides whether a graph is planar, returning a combinatorial embedding or a Kuratowski subdivision.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Use the left-right planarity test (de Fraysseix-Rosenstiehl, in Brandes' formulation) on the visitor from `dfs-events`. The embedding is a rotation system, checked by tracing faces and Euler's formula per component; the witness is a subdivision of K5 or K3,3, checked as such. The left-right test does not yield the subdivision directly; extracting it by deleting each edge in turn and re-testing, as NetworkX does, is acceptable, and the documentation states its cost. Parallel edges and self-loops do not affect planarity; document how the embedding places them. Recorded cost is the face count of a planar graph; a non-planar graph is `Infeasible` with the witness, so manifest instances are planar. Solver id `graph.planarity`. G12 work is later and on demand. Add its registry entry at experimental when it lands (AGENTS.md); `promote-g12` (graph-076) now covers maximal cliques only, so write this algorithm's promotion and binding tasks when it is unparked. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. Apply "Benchmarks", "Recorded cost", "Solver ids" and "Command line" from the [brief](../brief.md). `benchmarks/crosscheck.py` raises on a manifest whose solver it has no case for, so add a case: NetworkX's `check_planarity` gives the reference.

## Done when

- [ ] An independent checker confirms an embedding by Euler's formula and a Kuratowski subdivision by its structure, and refuses deliberately wrong ones.
- [ ] The verdict agrees with a brute-force oracle on small generated graphs, and grids, trees and K5 or K3,3 subdivisions get the expected verdicts.
- [ ] A path of a million nodes runs without overflowing the stack.
- [ ] A property test shows that permuting the input edges leaves the verdict unchanged.
- [ ] `campion graph planarity` works on a `p edge` file. An adapter, a command, a manifest of its own, a documentation page and a `benchmarks/crosscheck.py` case exist.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/graph-planarity.toml`; a dirty-checkout warning is expected here.
- Run `just crosscheck`.
