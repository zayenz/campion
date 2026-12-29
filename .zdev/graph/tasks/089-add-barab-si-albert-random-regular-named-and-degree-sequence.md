+++
schema_version = 1
id = "graph-089"
key = "more-generators"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "low"
blocked_by = []
+++
# Add Barabási-Albert, random regular, named and degree-sequence generators

Unparked by the user on 2026-12-29 (graph-101): the classical toolbox wants these generators without waiting for a manifest.

## Outcome

Seeded generators give Barabási-Albert graphs, random regular graphs, named graphs and graphs realising a degree sequence by Havel-Hakimi.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Follow `crates/campion-graph/src/generators.rs`: seeded, deterministic, behind the `generators` feature, with `GeneratorError` on bad parameters. Random regular graphs are simple, by pairing with rejection or a stated equivalent. Named graphs are a small fixed set, such as Petersen, the Platonic graphs and the Heawood graph. Havel-Hakimi refuses a sequence that is not graphical. Add manifest sources only when a manifest uses them.

## Done when

- [ ] Each generator gives the same graph for the same seed and refuses invalid parameters with an error.
- [ ] Barabási-Albert graphs have the expected edge count, random regular graphs are simple with every degree equal, and named graphs have their known node and edge counts and degree sequences.
- [ ] Havel-Hakimi realises exactly the given sequence, and refuses a sequence exactly when the Erdős-Gallai test does.

## Validation

- Run `just rust`.
