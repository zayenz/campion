+++
schema_version = 1
id = "graph-010"
key = "dimacs-formats"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-004"]
+++
# Read and write DIMACS p asn, p max and p sp files

## Outcome

`campion-graph` reads and writes assignment, max-flow and shortest-path instances in their DIMACS forms, beside `p edge`.

## Context

Follow the `edge-format` task. See "Formats" in [algorithm-catalogue.md](../background/algorithm-catalogue.md): arc fields depend on the problem, and readers dispatch on the `p` line, never the extension. `p max` also carries the `n ID s` and `n ID t` lines. `p sp` gives a `Digraph` with weights, and `campion-path-search` reuses it, so it lives here. `p asn` gives a bipartite `Graph` with `Sides`.

## Done when

- [ ] A tiny fixture of each form reads to the expected graph, weights and terminals or sides.
- [ ] Writing then reading a generated instance gives the same instance for each form.
- [ ] A missing terminal, a wrong arc count and a node id out of range each give a read error with its line number.

## Validation

- Run `just rust`.
