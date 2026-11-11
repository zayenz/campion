+++
schema_version = 1
id = "graph-060"
key = "hao-orlin"
area = "graph"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["graph-059"]
+++
# Add the Hao-Orlin directed global minimum cut

## Outcome

`campion graph global-min-cut --algorithm hao-orlin` finds a minimum cut of a directed graph, the least capacity leaving any proper nonempty node set.

## Context

Stage G11 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). A directed global minimum cut is missing today: Stoer-Wagner (`crates/campion-graph/src/cut/stoer_wagner.rs`) is undirected only. Hao-Orlin runs push-relabel phases with a growing sink set and dormant nodes, on the internals from `push-relabel`, at the cost of one max flow. The reader dispatches on the problem line: a `p sp` file is a directed graph whose weights are capacities, and a `p edge` file an undirected one, on which the result must equal Stoer-Wagner. The library returns the cut as a node set; its capacity is checkable directly, and the page states that optimality rests on the tests below rather than a certificate. `--algorithm` on `global-min-cut` defaults to Stoer-Wagner. Recorded cost is the cut value. Solver id `graph.hao_orlin`. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost", "Solver ids" and "Command line" from the [brief](../brief.md). `benchmarks/crosscheck.py` raises on a manifest whose solver it has no case for, so add a case: NetworkX has no directed global cut, so take the least `minimum_cut_value` from node 1 to every other node and back.

## Done when

- [ ] A checker recomputes a cut's capacity from the input and refuses a wrong value or an empty or full side.
- [ ] The cut value agrees with a brute-force oracle over node subsets on small generated digraphs, and with the least of the Dinic cuts from one node to every other and back on larger ones.
- [ ] On undirected input the value equals Stoer-Wagner's.
- [ ] A property test shows that permuting the input edges leaves the cut value unchanged.
- [ ] `campion graph global-min-cut --algorithm hao-orlin` works on a `p sp` file. An adapter, a command, a manifest of its own, a documentation page and a `benchmarks/crosscheck.py` case exist.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/graph-hao-orlin.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
- Run `just crosscheck`.
