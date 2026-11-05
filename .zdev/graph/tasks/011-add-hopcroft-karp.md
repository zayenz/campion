+++
schema_version = 1
id = "graph-011"
key = "hopcroft-karp"
area = "graph"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["graph-007", "graph-006"]
+++
# Add Hopcroft-Karp

## Outcome

Maximum bipartite matching runs through a reusable workspace, with a König cover as its certificate, and the crate has shared matching checkers.

## Context

Read "Bipartite cardinality", "Certificates" and "Recommended tiering" in [matching.md](../background/matching.md). Use the Duff-Wiberg pass and a minimum-degree start. A matching stores a mate per node, as half-edges so that parallel edges stay distinct. The checkers come first, because every later matching task is tested against them. They are independent of any solver. Use the allocator from `alloc-counter`. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost" and "Solver ids" from the [brief](../brief.md). `lowest_accepted_cost` and `assert_claims_hold` in `campion-testkit` assume minimising, so do not use them on a maximising problem.

## Done when

- [ ] A checker rejects a set of edges that is not a matching, and a claimed König cover that misses an edge or differs in size from the matching. A brute-force oracle gives the maximum matching size on small graphs.
- [ ] Hopcroft-Karp agrees with the oracle on small generated bipartite graphs, and its König cover passes the checker on every result.
- [ ] `MatchingWorkspace` repeats a solve without allocating, shown by a test with a counting allocator.
- [ ] `campion graph bipartite-matching` works on a `p edge` file, deriving sides with `two_colour`, and reports a non-bipartite graph as an error.
- [ ] An adapter, a command, a manifest of its own and a documentation page exist.
- [ ] The documentation of `Status::Optimal`, `Outcome::Optimal`, `Outcome::lower_bound` and the run record's `lower_bound` in `campion-core` and `campion-runner` fits a problem that maximises, as the brief's "Recorded cost" decision requires.
- [ ] A property test shows that permuting the input edges leaves the optimal value unchanged.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
