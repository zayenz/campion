+++
schema_version = 1
id = "graph-004"
key = "edge-format"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["graph-003"]
+++
# Read and write DIMACS p edge files

## Outcome

A `formats` feature reads and writes undirected weighted graphs in the DIMACS `p edge` form, with or without a cost on each edge.

## Context

Read "Instance formats" in `docs/architecture.md`, and "Formats" in [algorithm-catalogue.md](../background/algorithm-catalogue.md). Put the reader spec in `crates/campion-graph/formats/` and check it with `gecode_iris::iris!`, as `crates/campion-pbqp/src/formats` does, with a hand-written writer. The matching and colouring forms share `p edge` and differ by a third field, so the reader accepts both, and an edge with no cost has cost 1. DIMACS ids are 1-based. Later tasks add `p asn`, `p max` and `p sp` beside this one.

## Boundaries

- Do not contribute the spec to Iris here.

## Done when

- [ ] A tiny fixture reads to the expected `Graph` and `i64` weights.
- [ ] Writing then reading a generated graph gives the same graph and weights, including parallel edges.
- [ ] A wrong edge count, a node id out of range and a missing `p` line each give a read error with its line number.

## Validation

- Run `just rust`.
