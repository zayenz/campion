+++
schema_version = 1
id = "network-015"
key = "hits"
area = "network"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["network-012"]
+++
# Add HITS hubs and authorities

## Outcome

`campion-network` gives HITS hub and authority scores with residuals for both, through `network.hits` with a command, a manifest and a page.

## Context

Read "Float checks" in the [brief](../brief.md). Reuse the iteration and residual machinery from `pagerank`. Authorities are the principal eigenvector of AᵀA and hubs that of AAᵀ, each normalised to sum 1 as NetworkX does; the result reports the residual of both eigen-equations, and a checker recomputes them. When the principal eigenvalue is not simple, as on some disconnected graphs, the vector is not unique: return a typed error or apply a documented policy, and test it. The oracle is a dense symmetric eigensolver on AᵀA and AAᵀ for small graphs. An empty graph gives empty vectors after zero iterations. The recorded cost is the iteration count. Follow the registered path `network-crate` set: adapter, `campion network` command with a CLI test, bench arm, manifest with its test, page and a `benchmarks/crosscheck.py` arm. Apply "Recorded cost" in the brief: the summary is narrowed to `i64` by a checked conversion, an overflow is an error, and the full result stays in the library result. The registry entry and the measured figures belong to `promote-network`.

## Done when

- [x] On small generated digraphs and graphs with a simple principal eigenvalue, including self-loops and parallel edges, hubs and authorities agree with the dense oracle within a stated tolerance, sum to 1, and their residuals match a recomputation.
- [x] A graph whose principal eigenvalue is not simple gives the typed error or follows the documented policy, and an unconverged run is never reported as converged.
- [x] A property test shows that relabelling nodes permutes the result: exactly for integer and rational outputs, and within a stated tolerance for floating outputs.
- [x] The workspace repeats a solve without allocating, shown by a test with a counting allocator.
- [x] `campion network hits` works on a file. An adapter, `benchmarks/network-hits.toml` and `docs/algorithms/network-hits.md` exist.
- [x] `just crosscheck` compares hubs and authorities with NetworkX's `hits` within a stated tolerance, with no mismatch.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/network-hits.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-network`.
- Run `just crosscheck`.

## Result

campion-network gives HITS hub and authority scores with residuals of both eigen-equations and a free checker, through network.hits with a campion network hits command, bench arm, manifest benchmarks/network-hits.toml, page docs/algorithms/network-hits.md and a crosscheck arm against NetworkX.

Validation:

- just rust passed
- just bench benchmarks/network-hits.toml passed (dirty-checkout warning expected)
- just crosscheck passed with no mismatch
- git diff --check passed after the documentation repair; independent verification verdict pass
