+++
schema_version = 1
id = "pbqp-070"
key = "elim-order"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
slice = "primal"
blocked_by = ["pbqp-068"]
+++
# Add a min-fill elimination order and tree decomposition to campion-graph

## Outcome

campion-graph computes a min-fill elimination order and the tree decomposition it induces, as an ordinary campion-graph algorithm with tests, a documentation page, a manifest and a NetworkX cross-check.

## Context

D10 in `brief.md` settles that S4's elimination order and tree decomposition are an ordinary `campion-graph` algorithm with that crate's tests, docs page and maturity, which PBQP calls on its interaction graph; LNS neighbourhoods use its clusters, and S5b's CABS and component decomposition can reuse it. Follow an existing campion-graph algorithm such as `graph.scc` for module layout, registry entry, documentation page, runner and CLI access, manifest and the `just crosscheck` comparison; NetworkX offers `treewidth_min_fill_in` for the width.

## Boundaries

- General graphs only; no PBQP types in campion-graph.
- Binding exposure is not part of this task.

## Done when

- [ ] campion-graph returns a min-fill elimination order and its tree decomposition with width, and documents the tie-breaking rule.
- [ ] Tests check with an independent checker that every decomposition covers each edge and has connected bags per vertex, on generated graphs, and that the width is exact on chordal graphs.
- [ ] The algorithm is registered with a documentation page, a manifest and a `just crosscheck` comparison of width against NetworkX's min-fill heuristic.

## Validation

- Run `just check` and `just crosscheck` on the new manifest.
