+++
schema_version = 1
id = "path-search-005"
key = "contraction-hierarchies"
area = "path-search"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["path-search-001"]
+++
# Add contraction hierarchies

## Outcome

Callers can preprocess a graph into a contraction hierarchy and answer repeated shortest-path queries much faster than Dijkstra, with the same distances.

## Context

The research has no section on this, because it was a likely exclusion before the user asked for it. Read Geisberger, Sanders, Schultes and Delling, "Contraction Hierarchies" (2008) first, and `fast_paths` as a Rust reference (its licence must be confirmed before anything is ported). Build order by edge difference and lazy updates, with witness searches during contraction. A query is a bidirectional upward search. Preprocessing owns a private mutable overlay, because `Digraph` is immutable. The hierarchy is static: new weights mean a rebuild. Keep an ordinary query workspace with no allocation per query. Unpacking paths through shortcuts is part of the outcome. The solver is `path-search.contraction_hierarchy`, and the record's cost is the one distance. Add `divan` as a dev-dependency, as `docs/architecture.md` says microbenchmarks use it; nothing in the workspace does yet.

## Done when

- [ ] Query distances equal Dijkstra's on generated road-like grids and on random digraphs, for all sampled pairs.
- [ ] A query path, once unpacked, is a real path in the original graph with the reported length.
- [ ] Preprocessing is deterministic: the same graph and weights give the same hierarchy.
- [ ] A divan microbenchmark in the crate's `benches/` runs the same seeded source and target pairs on a generated grid of at least 100,000 nodes, through the hierarchy and through Dijkstra stopped at the target. The hierarchy is faster per query, and the documentation page states both figures.
- [ ] `campion path-search hierarchy` takes a `p sp` file, with `--source` defaulting to the first node and `--target` to the last, and reports that distance. An unreachable target gives an infeasible outcome, so manifest instances keep it reachable. A run record's elapsed time includes preprocessing, so it is not a query measure. A manifest and a documentation page exist.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-paths`.
- Run `cargo bench -p campion-path-search`.
