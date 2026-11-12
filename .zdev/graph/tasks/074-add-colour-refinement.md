+++
schema_version = 1
id = "graph-074"
key = "colour-refinement"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "low"
blocked_by = []
+++
# Add colour refinement

## Outcome

Colour refinement (1-WL) gives the coarsest stable colouring of a graph, refining an optional initial colouring, with colours named canonically.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Use Berkholz-Bonsma-Grohe's O((n + m) log n) refinement. Colour names must be canonical: they depend only on the isomorphism class of the coloured graph, not on node ids or edge order. The PBQP area found colour refinement useful for interchangeable register options (`.zdev/pbqp/brief.md`, decision 15). Parallel edges count as multiplicities. It is a building block, with no registry entry, command or manifest ("Registered or not" in the brief's [Classical toolbox](../brief.md#classical-toolbox-2026-11-11)).

## Done when

- [x] The result is stable: nodes of one colour have the same number of neighbours of each colour.
- [x] The partition equals that of naive iterated refinement on small generated graphs, with and without an initial colouring.
- [x] Relabelling the nodes of a graph relabels the colours accordingly and leaves every colour name unchanged.

## Validation

- Run `just rust`.

## Result

Added colour refinement (1-dimensional Weisfeiler-Leman) to campion-graph with Hopcroft-style splitting in O((n + m) log n) and canonical colour names, via stable_colouring and refine.

Validation:

- just rust passed (fmt, clippy -D warnings, workspace tests, rustdoc -D warnings); colour_refinement proptests cover stability, agreement with naive refinement and canonical names under relabelling.
