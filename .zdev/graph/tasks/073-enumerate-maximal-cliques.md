+++
schema_version = 1
id = "graph-073"
key = "maximal-cliques"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "low"
blocked_by = ["graph-041"]
+++
# Enumerate maximal cliques

## Outcome

`campion graph maximal-cliques` enumerates every maximal clique of a graph, streaming each to the caller, who can stop early.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11), which the area keeps active after the external review of 2026-12-12 trimmed G12; the brief's "Order of work" says why. Tomita pivoting in degeneracy order (Eppstein-Strash, arXiv 1103.0318), using the order from `degeneracy`. The library hands each maximal clique to a callback exactly once and never materialises the full list, so memory does not grow with the count; the callback returns whether to continue, and a stop ends the enumeration at once. The clique area leaves maximal clique enumeration here (`.zdev/clique/brief.md`, Boundaries). Parallel edges and self-loops are ignored. Recorded cost is the number of maximal cliques, a summary under "Recorded cost", checked for overflow. Solver id `graph.maximal_cliques`. Add its registry entry at experimental when it lands (AGENTS.md); `promote-g12` (graph-076) records its figures and raises it to preview, and bindings follow that. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. Apply "Benchmarks", "Recorded cost", "Solver ids" and "Command line" from the [brief](../brief.md). `benchmarks/crosscheck.py` raises on a manifest whose solver it has no case for, so add a case: NetworkX's `find_cliques` gives the count.

## Done when

- [x] Every reported set is a clique that no node extends, and none is reported twice.
- [x] The cliques equal a brute-force enumeration on small generated graphs.
- [x] A callback that asks to stop ends the enumeration at once.
- [x] A property test shows that permuting the input edges leaves the set of maximal cliques unchanged.
- [x] `campion graph maximal-cliques` works on a `p edge` file. An adapter, a command, a manifest of its own, a documentation page, an experimental entry in `algorithms.toml` and a `benchmarks/crosscheck.py` case exist.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/graph-maximal-cliques.toml`; a dirty-checkout warning is expected here.
- Run `just crosscheck`.

## Result

Added maximal clique enumeration by Bron-Kerbosch with Tomita pivoting over the degeneracy order, calling back each clique in ascending order without storing the list, with a brute-force oracle, the BronKerbosch runner adapter, the maximal-cliques CLI command, a benchmark manifest, docs, an experimental algorithms.toml entry, the facade registry entry and a NetworkX crosscheck case.

Validation:

- just rust passed (clippy -D warnings, tests, rustdoc); just bench benchmarks/graph-maximal-cliques.toml passed with no contradictions; just crosscheck passed with 0 mismatches (10 maximal-cliques checks agree with NetworkX); independently verified against snapshot Wd8e3800d396dc3c5.
