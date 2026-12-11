+++
schema_version = 1
id = "path-search-024"
key = "difference-bounded-path"
area = "path-search"
status = "done"
complexity = "standard"
afk = true
priority = "low"
blocked_by = []
+++
# Find a bounded path among older difference constraints

## Outcome

`DifferenceConstraints` answers whether the constraints older than a given mark contain a path from one node to another of total weight at most a given bound, and returns such a path as constraint ids when one exists.

## Context

A difference-logic theory explains a propagated atom x − y ≤ c lazily: when the SAT solver asks, it needs a walk of constraints from y to x with weight at most c, using only constraints present when the atom was propagated, that is, those older than the mark of that moment. vallmo's SMT solver runs its own bounded Dijkstra over a mirrored adjacency for this. Because constraint ids are positions in `constraints()`, the constraints older than a mark are exactly the ids below its count. The current potentials satisfy every present constraint and so every older one, so reduced weights w + p(from) − p(to) are non-negative and Dijkstra with the workspace's `FourAryHeap` and stamped scratch (as `RepairScratch` does) is exact; the search can stop once the reduced distance shows the bound cannot be met. The returned path borrows the workspace like `Addition::Rejected`, so a warm query allocates nothing. This is a path query with a witness, which belongs in Campion; deciding when to propagate stays in vallmo.

## Boundaries

- Keep the existing public API and its documented behaviour; additions only.
- No propagation rule: the query answers one question per call.

## Done when

- [x] A documented method takes a source, a target, a bound and a mark, and returns either a path of constraint ids, all older than the mark, from source to target with total weight at most the bound, or that none exists; a source equal to the target with a non-negative bound gives the empty path.
- [x] A differential test on generated systems with random additions and rollbacks compares the answer with a Bellman-Ford shortest distance over the constraints older than a random valid mark, and checks that each returned path is a connected walk of older constraints whose weight is within the bound.
- [x] Once warm, queries within the capacity already reached allocate nothing, shown in the counting-allocator test.
- [x] A mark that has been rolled back is handled as the documentation states, consistent with `rollback`.

## Validation

- Run `just rust`.
- Run `git diff --check` and `zdev check --format json`.

## Result

DifferenceConstraints::bounded_path(source, target, bound, mark) returns a shortest path of constraints older than the mark when its weight is at most the bound, or None. It runs Dijkstra on reduced weights from the current potentials with bound pruning, borrows the workspace for the result, allocates nothing once warm, and panics on a rolled-back mark like rollback. Repair and query share the renamed SearchScratch buffers.

Validation:

- just rust passed
- git diff --check clean
- zdev check --format json passed
- independent verifier pass (codex gpt-6.1-sol, snapshot W1ef6ad4244182484)
