+++
schema_version = 1
id = "network-007"
key = "closeness"
area = "network"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["network-005", "network-022"]
+++
# Add closeness and harmonic closeness

## Outcome

`campion-network` gives every node's closeness and harmonic closeness, unweighted and weighted, through `network.closeness` with a command, a manifest and a page.

## Context

Read "Exactness", "Graph semantics" and "Recorded cost" in the [brief](../brief.md). Closeness is an exact rational with an f64 convenience, with the Wasserman-Faust correction for unreachable nodes; on a `Digraph` it uses incoming distances, matching NetworkX's defaults. Harmonic closeness sums 1/d over reachable nodes as an f64 in a fixed order, an exception the brief accepts, and tests compare it with an exact rational oracle on small graphs. Weighted variants accept strictly positive finite integer weights only; a zero, negative or infinite weight is a typed error. Reuse the distance workspaces from `network-crate`. An empty graph gives empty results. The recorded cost is the checked sum of finite distances over ordered pairs (s, t) with s ≠ t and t reachable from s, so an undirected pair counts twice and an empty or one-node graph records 0. `--harmonic` selects the variant, and the manifest measures closeness. Follow the registered path `network-crate` set: adapter, `campion network` command with a CLI test, bench arm, manifest with its test, page and a `benchmarks/crosscheck.py` arm. Apply "Recorded cost" in the brief: the summary is narrowed to `i64` by a checked conversion, an overflow is an error, and the full result stays in the library result. The registry entry and the measured figures belong to `promote-network`.

## Done when

- [ ] Closeness agrees exactly with the oracle, and harmonic closeness within a stated rounding bound of an exact rational oracle, on small generated graphs and digraphs, unweighted and weighted, including self-loops, parallel edges and disconnected graphs.
- [ ] A zero, negative or infinite weight gives the typed error, and an empty graph gives empty results.
- [ ] A property test shows that relabelling nodes permutes the result: exactly for integer and rational outputs, and within a stated tolerance for floating outputs.
- [ ] The workspace repeats a solve without allocating, shown by a test with a counting allocator.
- [ ] `campion network closeness` works on a file, with `--weighted` and `--harmonic`. An adapter, `benchmarks/network-closeness.toml` and `docs/algorithms/network-closeness.md` exist.
- [ ] `just crosscheck` compares both variants with NetworkX's `closeness_centrality` and `harmonic_centrality` within a stated tolerance, with no mismatch.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/network-closeness.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-network`.
- Run `just crosscheck`.
