+++
schema_version = 1
id = "network-011"
key = "leiden"
area = "network"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["network-010"]
+++
# Add Leiden communities

## Outcome

`campion-network` finds communities by seeded, deterministic Leiden, for modularity and CPM, with every community connected, through `network.leiden` with a command, a manifest and a page.

## Context

Read Traag, Waltman and van Eck from the [brief](../brief.md)'s sources, and "Float checks" and "Modularity is exact for integer weights" there. Extend the local moving and aggregation from `louvain` with the refinement phase, whose randomised choice takes the seed. Gains are compared exactly through the scaled integers from `modularity`. The brief's post-conditions are the acceptance test: every community is connected (inputs are undirected, per `modularity`), no single-node move improves the quality, and the evaluator from `modularity` recomputes it. As for Louvain, the run status is `Feasible`, never `Optimal`, the manifest carries no `known.optimum`, and the page presents quality against NetworkX as a comparison. The recorded cost is q·4m²·Q of the found partition, and 0 for an empty graph. NetworkX's `leiden_communities` may need a backend; if the installed NetworkX has no pure-Python form, compare quality with its Louvain. Follow the registered path `network-crate` set: adapter, `campion network` command with a CLI test, bench arm, manifest with its test, page and a `benchmarks/crosscheck.py` arm. Apply "Recorded cost" in the brief: the summary is narrowed to `i64` by a checked conversion, an overflow is an error, and the full result stays in the library result. The registry entry and the measured figures belong to `promote-network`.

## Done when

- [ ] On small generated graphs, including self-loops and parallel edges, the post-conditions hold for modularity and for CPM.
- [ ] On a graph built as in the paper's example, where Louvain leaves a community disconnected, Leiden's communities are connected.
- [ ] The same input and seed give the same partition, and the run status is `Feasible`.
- [ ] The workspace repeats a solve without allocating once warm, shown by a test with a counting allocator.
- [ ] `campion network leiden` works on a file, with `--seed`, `--resolution` and a CPM option. An adapter, `benchmarks/network-leiden.toml` with no known optimum, and `docs/algorithms/network-leiden.md` with the NetworkX quality comparison exist.
- [ ] `just crosscheck` recomputes Leiden's modularity with NetworkX's `modularity` and checks that each community is connected, prints the reference quality beside it, and fails only on a recomputation mismatch or a disconnected community.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/network-leiden.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-network`.
- Run `just crosscheck`.
