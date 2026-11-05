+++
schema_version = 1
id = "graph-011"
key = "hopcroft-karp"
area = "graph"
status = "done"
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

- [x] A checker rejects a set of edges that is not a matching, and a claimed König cover that misses an edge or differs in size from the matching. A brute-force oracle gives the maximum matching size on small graphs.
- [x] Hopcroft-Karp agrees with the oracle on small generated bipartite graphs, and its König cover passes the checker on every result.
- [x] `MatchingWorkspace` repeats a solve without allocating, shown by a test with a counting allocator.
- [x] `campion graph bipartite-matching` works on a `p edge` file, deriving sides with `two_colour`, and reports a non-bipartite graph as an error.
- [x] An adapter, a command, a manifest of its own and a documentation page exist.
- [x] The documentation of `Status::Optimal`, `Outcome::Optimal`, `Outcome::lower_bound` and the run record's `lower_bound` in `campion-core` and `campion-runner` fits a problem that maximises, as the brief's "Recorded cost" decision requires.
- [x] A property test shows that permuting the input edges leaves the optimal value unchanged.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.

## Result

Maximum bipartite matching runs through a reusable MatchingWorkspace with a König cover as its certificate, the crate has shared matching checkers and a size oracle, and the adapter, command, manifest and page exist. Core and runner wording fits a maximising problem.

Validation:

- just rust passed
- just bench benchmarks/graph-hopcroft-karp.toml passed
- just check passed
- just msrv passed
- zdev check graph passed
- git diff --check passed
- Independent review matched a separate solver on 3,203 graphs; its one finding, that the manifest never exercised the search, was corrected and a focused recheck closed it: disabling the search now fails the manifest test, and maximum flow confirmed optimum 46284
