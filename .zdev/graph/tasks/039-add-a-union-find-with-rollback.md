+++
schema_version = 1
id = "graph-039"
key = "rollback-union-find"
area = "graph"
status = "open"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = []
+++
# Add a union-find with rollback

## Outcome

A union-find without path compression records its unions and can undo them back to a saved mark.

## Context

Stage G8 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11); the [roadmap note](../../_notes/roadmap-2026-11.md), section 1, names the check. `UnionFind` in `crates/campion-graph/src/union_find.rs` compresses paths, which rollback cannot undo cheaply, so this is a separate type beside it using union by rank or size alone, not a mode of the existing one. It is a building block, with no registry entry, command or manifest ("Registered or not" in the brief's [Classical toolbox](../brief.md#classical-toolbox-2026-11-11)).

## Done when

- [ ] A differential test agrees with a fresh `UnionFind` built from the surviving unions, on every pair of nodes, after random interleavings of unions, marks and rollbacks.
- [ ] Rolling back to a mark restores exactly the sets at that mark, including with nested marks.

## Validation

- Run `just rust`.
