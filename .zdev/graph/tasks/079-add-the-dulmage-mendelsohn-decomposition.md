+++
schema_version = 1
id = "graph-079"
key = "dulmage-mendelsohn"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "low"
blocked_by = []
+++
# Add the Dulmage-Mendelsohn decomposition

## Outcome

The Dulmage-Mendelsohn decomposition of a bipartite graph gives its coarse and fine parts and says which edges lie in some maximum matching.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11); it serves alldifferent and GCC filtering in vallmo. Build it from a maximum matching (`MatchingWorkspace`, `graph-011`) and alternating reachability: the coarse decomposition into the under-determined, over-determined and square parts, and the fine decomposition of the square part by strongly connected components (`graph-024`). Bipartite input uses `Sides` as matching does. It is a building block, with no registry entry, command or manifest ("Registered or not" in the brief's [Classical toolbox](../brief.md#classical-toolbox-2026-11-11)).

## Done when

- [x] An edge is reported as lying in some maximum matching exactly when brute force finds one containing it, on small generated bipartite graphs.
- [x] The coarse parts agree with their definition by alternating reachability from unmatched nodes, checked independently, and the fine parts of the square part have perfect matchings.
- [x] The decomposition is the same for every maximum matching it starts from.

## Validation

- Run `just rust`.

## Result

campion_graph::dulmage_mendelsohn builds the Dulmage-Mendelsohn decomposition of a Sides bipartite graph from a maximum matching: coarse under-determined, over-determined and square parts by alternating reachability from free nodes, fine blocks of the square part by strongly connected components, and per-edge membership in some maximum matching.

Validation:

- Property tests: per-edge membership matches brute force; coarse parts match an independent free-node oracle and each fine block has a perfect matching; every brute-forced maximum matching gives the same decomposition.
- just rust passed (fmt, clippy -D warnings, workspace tests, rustdoc -D warnings).
