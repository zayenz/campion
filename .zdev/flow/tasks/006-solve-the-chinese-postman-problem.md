+++
schema_version = 1
id = "flow-006"
key = "chinese-postman"
area = "flow"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["flow-003", "path-search-004", "graph-022"]
+++
# Solve the Chinese postman problem

## Outcome

The Chinese postman problem is solved on directed and undirected graphs, giving a shortest closed walk over every edge with a checkable certificate. It is reached as `campion flow chinese-postman`, with a manifest and a documentation page.

## Context

Roadmap section 3, row F5. On a digraph, the extra traversals are a min-cost flow from nodes with more in-arcs to nodes with more out-arcs, solved by SSP and certified by its potentials. On an undirected graph, take shortest paths between the odd-degree nodes (`campion_path_search::johnson`, or repeated Dijkstra, since weights are non-negative), then `campion_graph::matching::minimum_weight_perfect_matching` on the odd nodes. That result is certified by the weighted matching checker and the path checker. An Euler circuit over the graph and the duplicated edges gives the walk. Weights are non-negative, and a negative weight is an error. The command reads `p edge` (undirected) and `p sp` (directed) files through `campion_graph::formats::read`, which dispatches on the `p` line. The solver id is `flow.chinese_postman`, and the recorded cost is the walk's weight.

## Done when

- [ ] The cost agrees with a brute-force oracle on small generated graphs and digraphs.
- [ ] A test checks from the input that the walk is closed, uses every edge at least once, follows arc directions on a digraph and has the reported weight.
- [ ] Directed results pass the flow checker, and undirected results the path and weighted matching checkers.
- [ ] A disconnected graph, or a digraph that is not strongly connected on the nodes with edges, gives an infeasible outcome with a witness that a test checks.
- [ ] A property test shows that permuting the edges leaves the cost unchanged.
- [ ] `campion flow chinese-postman` works on `p edge` and `p sp` files, and `benchmarks/flow-chinese-postman.toml` and `docs/algorithms/flow-chinese-postman.md` exist.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/flow-chinese-postman.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-flow`.
