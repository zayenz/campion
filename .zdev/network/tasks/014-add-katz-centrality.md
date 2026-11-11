+++
schema_version = 1
id = "network-014"
key = "katz"
area = "network"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["network-012"]
+++
# Add Katz centrality

## Outcome

`campion-network` gives Katz centrality with a checked convergence condition and an affine residual, through `network.katz` with a command, a manifest and a page.

## Context

Read "Float checks" in the [brief](../brief.md). Reuse the iteration and residual machinery from `pagerank`. The result is x = αAᵀx + β1 (unnormalised). α must be finite and non-negative (a typed error otherwise). If α times the largest weighted in-degree is below 1, convergence is guaranteed; otherwise the iteration runs to its iteration limit and returns a typed non-convergence error if the residual has not fallen below the tolerance. A graph with no arcs converges for every such α. The result reports the affine residual ‖x − αAᵀx − β1‖, and a checker recomputes it. State and test how self-loops and parallel edges count. The oracle is a dense linear solve of (I − αAᵀ)x = β1 on small graphs. An empty graph gives an empty vector after zero iterations. The recorded cost is the iteration count. Follow the registered path `network-crate` set: adapter, `campion network` command with a CLI test, bench arm, manifest with its test, page and a `benchmarks/crosscheck.py` arm. Apply "Recorded cost" in the brief: the summary is narrowed to `i64` by a checked conversion, an overflow is an error, and the full result stays in the library result. The registry entry and the measured figures belong to `promote-network`.

## Done when

- [ ] On small generated graphs and digraphs, including self-loops and parallel edges, the vector agrees with the dense linear solve within a stated tolerance, and the residual matches a recomputation.
- [ ] A negative or non-finite α gives the typed error, a non-converging α (for example above 1/λmax) gives the non-convergence error, and the checker rejects a perturbed vector.
- [ ] A property test shows that relabelling nodes permutes the result: exactly for integer and rational outputs, and within a stated tolerance for floating outputs.
- [ ] The workspace repeats a solve without allocating, shown by a test with a counting allocator.
- [ ] `campion network katz` works on a file, with `--alpha` and `--beta`. An adapter, `benchmarks/network-katz.toml` and `docs/algorithms/network-katz.md` exist.
- [ ] `just crosscheck` compares the vector with NetworkX's `katz_centrality(..., normalized=False)` within a stated tolerance, with no mismatch.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/network-katz.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-network`.
- Run `just crosscheck`.
