+++
schema_version = 1
id = "graph-092"
key = "hall-set"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = []
+++
# Return a Hall set when a bipartite matching leaves a left node free

## Outcome

When a maximum matching of what a view shows leaves a left node free, `MatchingWorkspace` returns the left nodes reachable from that node by alternating paths, a Hall set whose visible neighbourhood has one node fewer than the set, and an independent checker confirms any claimed Hall set.

## Context

vallmo's CP solver explains an all-different failure by a Hall set: variables whose domains together hold fewer values than there are variables. Downing, Feydy and Stuckey (CPAIOR 2011, `Explaining alldifferent`) take the nodes visited by the failed augmenting search from one free variable, which is smaller than the set read off the whole König cover and gives shorter explanations. `MatchingWorkspace` (`crates/campion-graph/src/matching/hopcroft_karp.rs`) already holds the matching, the cover and BFS buffers; the assignment solver's `check_violator` is the precedent for a violator and its checker. The search runs on demand for a free left node the caller names, reuses the workspace's buffers and returns the set as a borrowed slice. The neighbourhood is the right nodes the set's visible edges reach; returning it too is the implementer's choice.

## Boundaries

- Keep the results of the existing matching calls unchanged.

## Done when

- [x] An independent checker accepts a left node set whose visible neighbourhood is smaller than the set, and refuses deliberately wrong sets under the same view.
- [x] On small generated bipartite graphs with random views, after both `maximum_bipartite_in` and `repair`, every free left node yields a set the checker accepts, whose neighbourhood is exactly one node smaller than the set.
- [x] Once warm, finding a Hall set allocates nothing, shown by a test with a counting allocator.
- [x] Asking for a Hall set from a matched or hidden node returns a typed error.

## Validation

- Run `just rust`.

## Result

Add MatchingWorkspace::hall_set, which returns a Hall set certificate of non-perfectness from a free node after a maximum matching, and Instance::check_hall_set, an independent checker, with typed HallSetError and Violation variants.

Validation:

- cargo test --workspace --locked passed, including the new Hall-set unit, property, allocation, error and stale-view tests and the doctest
- cargo clippy, feature-gated clippy and tests for campion-cli and campion-bench, and cargo doc with warnings as errors passed (just rust steps)
