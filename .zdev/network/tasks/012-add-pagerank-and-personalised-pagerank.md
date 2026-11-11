+++
schema_version = 1
id = "network-012"
key = "pagerank"
area = "network"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["network-005"]
+++
# Add PageRank and personalised PageRank

## Outcome

`campion-network` computes PageRank and personalised PageRank by power iteration, with an explicit dangling-node policy and a residual certificate, through `network.pagerank` with a command, a manifest and a page.

## Context

Read "Float checks" and "Determinism" in the [brief](../brief.md), and Gleich from its sources. Iterate pull-based over in-arcs, summing in a fixed order. The residual r = ‖x − (αPᵀx + (1−α)v)‖₁ bounds ‖x − x*‖₁ ≤ r/(1−α); the result reports r and the bound, and a checker recomputes r from the input and x alone. The dangling-node policy is an explicit argument, and one option matches NetworkX. A `Graph` counts as a digraph with both directions. State and test how self-loops and parallel edges count. The oracle solves the dense system (I − αPᵀ)x = (1−α)v directly on small graphs. An empty graph gives an empty vector after zero iterations. The recorded cost is the iteration count. Follow the registered path `network-crate` set: adapter, `campion network` command with a CLI test, bench arm, manifest with its test, page and a `benchmarks/crosscheck.py` arm. Apply "Recorded cost" in the brief: the summary is narrowed to `i64` by a checked conversion, an overflow is an error, and the full result stays in the library result. The registry entry and the measured figures belong to `promote-network`.

## Done when

- [ ] PageRank and personalised PageRank agree with the dense oracle within the residual bound on small generated graphs and digraphs, including dangling nodes, self-loops and parallel edges, under each dangling policy.
- [ ] The checker accepts the solver's vector and rejects a perturbed one whose residual exceeds the claim.
- [ ] An α outside (0, 1) and a personalisation vector that is negative or does not sum to one are errors, and reaching the iteration limit returns the vector with its residual, marked unconverged.
- [ ] A property test shows that relabelling nodes permutes the result: exactly for integer and rational outputs, and within a stated tolerance for floating outputs.
- [ ] The workspace repeats a solve without allocating, shown by a test with a counting allocator.
- [ ] `campion network pagerank` works on a file, with `--alpha`. An adapter, `benchmarks/network-pagerank.toml` and `docs/algorithms/network-pagerank.md` exist.
- [ ] `just crosscheck` compares the vector with NetworkX's `pagerank` within the residual bound and NetworkX's tolerance, with no mismatch.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/network-pagerank.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-network`.
- Run `just crosscheck`.
