+++
schema_version = 1
id = "network-010"
key = "louvain"
area = "network"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["network-009"]
+++
# Add Louvain communities

## Outcome

`campion-network` finds communities by seeded, deterministic Louvain with checked post-conditions, through `network.louvain` with a command, a manifest and a page.

## Context

Read "Determinism", "Float checks" and "Modularity is exact for integer weights" in the [brief](../brief.md). Louvain is the stepping stone to Leiden and its cross-check: `leiden` reuses the local moving and aggregation built here. Node order comes from the seed, and gains are compared exactly through the scaled integer q·4m²·Q from `modularity`, so a run depends only on the input and the seed. Louvain is a heuristic: the run status is `Feasible`, never `Optimal`, and its manifest carries no `known.optimum`. The recorded cost is q·4m²·Q of the found partition, and 0 for an empty graph; the certificate is each node's community. Manifests use the planted-partition generator through a new `Source` variant in `crates/campion-bench/src/manifest.rs`. The command takes `--seed` and `--resolution` (default 1), and the manifest measures the defaults. NetworkX gives a different partition, so compare quality, not partitions, and present it on the page as a comparison. Follow the registered path `network-crate` set: adapter, `campion network` command with a CLI test, bench arm, manifest with its test, page and a `benchmarks/crosscheck.py` arm. Apply "Recorded cost" in the brief: the summary is narrowed to `i64` by a checked conversion, an overflow is an error, and the full result stays in the library result. The registry entry and the measured figures belong to `promote-network`.

## Done when

- [x] On small generated graphs, including self-loops and parallel edges, the evaluator's recomputed scaled modularity equals the reported one, and no single-node move improves it, compared exactly.
- [x] The same input and seed give the same partition, with communities numbered deterministically, and the run status is `Feasible`.
- [x] The workspace repeats a solve without allocating once warm, shown by a test with a counting allocator.
- [x] `campion network louvain` works on a file. An adapter, `benchmarks/network-louvain.toml` with no known optimum, and `docs/algorithms/network-louvain.md` with the NetworkX quality comparison exist.
- [x] `just crosscheck` recomputes Campion's modularity with NetworkX's `modularity`, prints it beside the modularity of NetworkX's `louvain_communities`, and fails only on a recomputation mismatch.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/network-louvain.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-network`.
- Run `just crosscheck`.

## Result

Added seeded, deterministic Louvain communities to campion-network with exact scaled-modularity gains, checked post-conditions, an allocation-free warm workspace, the network.louvain adapter, the campion network louvain command, a planted-partition manifest, a page with the NetworkX quality comparison and a crosscheck arm.

Validation:

- just rust: fmt and both clippy steps passed; remaining steps (workspace tests, experimental clippy and tests, cargo doc -D warnings) rerun separately and passed
- just bench benchmarks/network-louvain.toml: all three instances feasible
- just crosscheck: 0 mismatches; Louvain modularity matches NetworkX on all three instances
