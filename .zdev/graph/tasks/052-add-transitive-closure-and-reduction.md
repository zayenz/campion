+++
schema_version = 1
id = "graph-052"
key = "transitive-closure"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Add transitive closure and reduction

## Outcome

Library functions give the transitive closure and a transitive reduction of a `Digraph` through its condensation, with closure rows as bitsets.

## Context

Stage G10 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11); the [roadmap note](../../_notes/roadmap-2026-11.md), section 1, has the check. Condense with `crates/campion-graph/src/scc.rs`, then fill bitset rows in reverse topological order of the condensation. Within each strongly connected component the reduction keeps a subgraph that preserves reachability (for example a spanning in-tree and out-tree from one node; a component need not have a cycle through all its nodes, as the bidirected path a↔b↔c shows), plus the condensation arcs that no other path implies. Every returned arc is an input arc. Minimality is promised only for DAG input. The clique area will introduce a bitset graph, `BitGraph` (`.zdev/clique/brief.md`), so keep the row bitset private and minimal here rather than pre-empting it. Document how parallel arcs and self-loops are treated and that the reduction of a graph with cycles is not unique. It is a building block, with no registry entry, command or manifest ("Registered or not" in the brief's [Classical toolbox](../brief.md#classical-toolbox-2026-11-11)).

## Done when

- [x] The closure agrees with a reachability oracle (BFS from every node) on small generated digraphs, with and without cycles.
- [x] Every arc of the reduction is an input arc, the closure of the reduction equals the closure of the input, and on DAGs removing any arc of the reduction changes its closure.
- [x] A property test shows that permuting the input edges leaves the closure unchanged.

## Validation

- Run `just rust`.

## Result

Added campion_graph::transitive with closure (reachability bitset rows over the SCC condensation) and reduction (kept condensation arcs plus in- and out-trees inside each component), as a building block with no registry entry.

Validation:

- just rust passed; tests/transitive.rs 8 of 8; independent verifier pass on snapshot W69b85150d850c44a
