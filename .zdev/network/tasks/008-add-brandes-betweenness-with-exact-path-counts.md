+++
schema_version = 1
id = "network-008"
key = "betweenness"
area = "network"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["network-005", "network-022"]
+++
# Add Brandes betweenness with exact path counts

## Outcome

`campion-network` gives node and edge betweenness by Brandes' algorithm, unweighted and weighted, with exact shortest-path counts that report overflow and an f64 variant, through `network.betweenness` with a command, a manifest and a page.

## Context

Read "Betweenness overflow", "Exactness", "Determinism" and "Recorded cost" in the [brief](../brief.md), and Brandes 2001 from its sources; rustworkx-core's `centrality` is a Rust reference. Sources run in id order. Shortest-path counts σ are checked `u128`, and an overflow is a typed error. Betweenness values are f64 computed from those exact counts and summed in a fixed order, an exception the brief accepts. The f64 variant counts σ in f64 too, and returns a typed error if any count or value becomes non-finite. Weighted betweenness accepts strictly positive finite integer weights only; a zero, negative or infinite weight is a typed error. Edge betweenness gives a value for each input edge; state how parallel edges share their pair's value. Normalisation follows NetworkX's options and is documented. An empty graph gives empty results. The oracle enumerates shortest paths on small graphs and computes exact rationals. Reuse the distance workspaces from `network-crate`. The recorded cost is the maximum unnormalised node betweenness with 3 decimal digits: the adapter's `digits` returns 3, so the stored cost is the value times 1000, rounded (`Adapter::digits` in `crates/campion-runner/src/lib.rs`; `campion-bench`'s `known.rs` compares at that scale). An empty graph records 0. Follow the registered path `network-crate` set: adapter, `campion network` command with a CLI test, bench arm, manifest with its test, page and a `benchmarks/crosscheck.py` arm. Apply "Recorded cost" in the brief: the summary is narrowed to `i64` by a checked conversion, an overflow is an error, and the full result stays in the library result. The registry entry and the measured figures belong to `promote-network`.

## Done when

- [x] Node and edge betweenness agree with the exact rational oracle within a stated rounding bound on small generated graphs, unweighted and weighted, directed and undirected, including self-loops and parallel edges.
- [x] Corner to corner on a 35×35 grid, where σ is C(68,34) and exceeds `u64`, the exact variant succeeds. A chain of 130 diamonds, with 2¹³⁰ shortest paths, gives the overflow error.
- [x] The f64 variant succeeds on a graph whose counts exceed f64's exact integer range (2⁵³), and returns its typed error once a count or value becomes non-finite.
- [x] A zero, negative or infinite weight gives the typed error, and an empty graph gives empty results.
- [x] A property test shows that relabelling nodes permutes the result: exactly for integer and rational outputs, and within a stated tolerance for floating outputs.
- [x] The workspace repeats a solve without allocating, shown by a test with a counting allocator.
- [x] `campion network betweenness` works on a file, with `--weighted` and `--edges`. An adapter, `benchmarks/network-betweenness.toml` and `docs/algorithms/network-betweenness.md` exist.
- [x] `just crosscheck` compares node and edge betweenness with NetworkX's unnormalised `betweenness_centrality` and `edge_betweenness_centrality` within a stated tolerance, and the recorded cost with NetworkX's maximum rounded to 3 decimal digits the same way, with no mismatch.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/network-betweenness.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-network`.
- Run `just crosscheck`.

## Result

Brandes node and edge betweenness, unweighted and weighted, with checked u128 shortest-path counts that report overflow and an f64 variant, checked against an exact rational oracle and exposed through the network.betweenness adapter, campion network betweenness, a bench manifest, a crosscheck arm, a documentation page and an experimental registry entry.

Validation:

- just rust passes
- just bench benchmarks/network-betweenness.toml runs (dirty-checkout warning expected)
- just crosscheck passes with no mismatch
- independent verification pass on snapshot Wfaff33c9725c7ec0; cargo test -p campion-bench the_betweenness_manifest passes; git diff --check clean
