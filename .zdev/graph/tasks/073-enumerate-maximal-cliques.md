+++
schema_version = 1
id = "graph-073"
key = "maximal-cliques"
area = "graph"
status = "open"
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

- [ ] Every reported set is a clique that no node extends, and none is reported twice.
- [ ] The cliques equal a brute-force enumeration on small generated graphs.
- [ ] A callback that asks to stop ends the enumeration at once.
- [ ] A property test shows that permuting the input edges leaves the set of maximal cliques unchanged.
- [ ] `campion graph maximal-cliques` works on a `p edge` file. An adapter, a command, a manifest of its own, a documentation page, an experimental entry in `algorithms.toml` and a `benchmarks/crosscheck.py` case exist.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/graph-maximal-cliques.toml`; a dirty-checkout warning is expected here.
- Run `just crosscheck`.
