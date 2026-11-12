+++
schema_version = 1
id = "graph-082"
key = "simple-cycles"
area = "graph"
status = "done"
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

- [x] Johnson's cycles equal a brute-force enumeration on small generated digraphs with parallel arcs and self-loops, each reported once.
- [x] A callback can stop the enumeration early.

## Validation

- Run `just rust`.

## Result

Add Johnson's simple-cycle enumeration in cycles::simple_cycles with an early-stopping edge-id callback, recomputing SCCs via SccWorkspace::solve_in, plus a brute-force oracle and tests.

Validation:

- just rust passed (fmt, clippy -D warnings, workspace tests including tests/cycles.rs and cycles doctests, rustdoc -D warnings)
- Proptest against brute_force::simple_cycles on digraphs up to 5 nodes and 12 edges with self-loops and parallel edges
