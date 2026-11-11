+++
schema_version = 1
id = "graph-082"
key = "simple-cycles"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "low"
blocked_by = []
+++
# Enumerate simple cycles by Johnson's algorithm

## Outcome

A library function streams the simple cycles of a digraph by Johnson's algorithm to a callback that can stop early.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Johnson's enumeration uses strongly connected components from `graph-024` and streams each cycle, as edge ids, to a callback that can stop early. Parallel arcs give distinct cycles and a self-loop is a cycle of length one; document that. It is a building block, with no registry entry, command or manifest ("Registered or not" in the brief's Classical toolbox).

## Done when

- [ ] Johnson's cycles equal a brute-force enumeration on small generated digraphs with parallel arcs and self-loops, each reported once.
- [ ] A callback can stop the enumeration early.

## Validation

- Run `just rust`.
