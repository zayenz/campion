+++
schema_version = 1
id = "network-013"
key = "eigenvector"
area = "network"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["network-012"]
+++
# Add eigenvector centrality

## Outcome

`campion-network` gives eigenvector centrality of a connected undirected graph with a reported residual, through `network.eigenvector` with a command, a manifest and a page.

## Context

Read "Float checks" and "Graph semantics" in the [brief](../brief.md). Reuse the iteration and residual machinery from `pagerank`. The result is x with Ax = λx, x > 0 and ‖x‖₂ = 1, on a connected `Graph` only; a disconnected graph, an empty graph and a `Digraph` give typed errors. Power iteration oscillates on bipartite graphs, so choose an iteration that converges there (NetworkX iterates on A + I) and say so on the page. The result reports ‖Ax − λx‖ and claims no distance bound from it. The oracle is a dense symmetric eigensolver on small graphs, compared by ‖x − x*‖∞ within a stated tolerance. The recorded cost is the iteration count. Follow the registered path `network-crate` set: adapter, `campion network` command with a CLI test, bench arm, manifest with its test, page and a `benchmarks/crosscheck.py` arm. Apply "Recorded cost" in the brief: the summary is narrowed to `i64` by a checked conversion, an overflow is an error, and the full result stays in the library result. The registry entry and the measured figures belong to `promote-network`.

## Done when

- [ ] On small generated connected graphs, including bipartite graphs, self-loops and parallel edges, the vector is within the stated tolerance of the dense oracle in ‖x − x*‖∞, positive and of unit Euclidean norm, and the reported residual matches a recomputation.
- [ ] A disconnected graph, an empty graph and a `Digraph` give their typed errors, and reaching the iteration limit is reported as unconverged, never as converged.
- [ ] A property test shows that relabelling nodes permutes the result: exactly for integer and rational outputs, and within a stated tolerance for floating outputs.
- [ ] The workspace repeats a solve without allocating, shown by a test with a counting allocator.
- [ ] `campion network eigenvector` works on a file. An adapter, `benchmarks/network-eigenvector.toml` and `docs/algorithms/network-eigenvector.md` exist.
- [ ] `just crosscheck` compares the vector with NetworkX's `eigenvector_centrality` within a stated tolerance, with no mismatch.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/network-eigenvector.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-network`.
- Run `just crosscheck`.
