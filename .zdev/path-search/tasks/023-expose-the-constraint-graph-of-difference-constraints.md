+++
schema_version = 1
id = "path-search-023"
key = "difference-adjacency"
area = "path-search"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Expose the constraint graph of difference constraints

## Outcome

A caller of `DifferenceConstraints` can list the present constraints leaving and entering each node, can read how many constraints a `Mark` covers, and can name nodes and constraints through `campion_path_search::difference_constraints` without depending on `campion-graph` directly.

## Context

vallmo's SMT solver uses `DifferenceConstraints` (`crates/campion-path-search/src/difference_constraints.rs`, from path-search-021) as its difference-logic theory. For theory propagation and lazy explanations it needs each node's present outgoing and incoming constraints and the constraint count at each mark. The workspace links outgoing constraints privately (`ConstraintGraph::outgoing`, newest first), keeps no incoming lists, and `Mark` is opaque, so vallmo currently mirrors both adjacencies and records a count per decision level beside each mark. Exposing these removes the mirror. Incoming lists must keep the module's properties: constant-time link and unlink of the newest constraint so `rollback` stays LIFO and cheap, and no allocation once warm within the capacity already reached (`tests/difference_constraints_allocation.rs`). `DifferenceConstraint`, `Addition::Rejected` and `constraints()` already speak in `campion_graph::NodeId` and `EdgeId`; a re-export beside them follows `campion-clustering`'s `pub use campion_graph::Ratio`.

## Boundaries

- Keep the existing public API and its documented behaviour; additions only.
- No propagation rule or bound query here; the bounded path query is a separate task and propagation belongs to vallmo.

## Done when

- [x] Documented methods return, for a node, the ids of the present constraints leaving it and entering it, with the iteration order stated; an unknown node is handled as the documentation states.
- [x] `Mark` documents and exposes the number of constraints it covers, equal to the length of `constraints()` when it was taken.
- [x] `NodeId` and `EdgeId` are re-exported from `campion_path_search::difference_constraints`, and the module example uses the re-export.
- [x] The existing differential test of random additions and rollbacks also checks after every step that the outgoing and incoming lists of every node equal those computed from `constraints()`, and the allocation test covers the new lists.

## Validation

- Run `just rust`.
- Run `git diff --check` and `zdev check --format json`.

## Result

DifferenceConstraints exposes outgoing(node) and incoming(node) iterators over present constraint ids (newest first; unknown node panics), Mark::constraint_count(), and re-exports NodeId and EdgeId. Incoming lists are linked and unlinked together with the outgoing ones, keeping LIFO rollback constant-time and warm use allocation-free.

Validation:

- just rust passed
- git diff --check clean
- zdev check --format json passed
- independent verifier pass (codex gpt-6.1-sol, snapshot Wdfedcd49ca0915f7)
