+++
schema_version = 1
id = "network-005"
key = "network-crate"
area = "network"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = ["network-001", "network-003"]
+++
# Add campion-network with the iFUB diameter

## Outcome

A new family crate, `campion-network`, gives the exact unweighted diameter of a `Graph` by iFUB, with a witness, an independent checker, `campion network diameter`, a manifest and a documentation page.

## Context

This is the crate's tracer. Read the [brief](../brief.md), "Settled decisions" in the `graph` [brief](../../graph/brief.md), and "Family crates" and "Maturity" in `docs/architecture.md`, then copy how `path-search-001` created `campion-path-search`: its `Cargo.toml` and `src/runner.rs`, its subcommand in `crates/campion-cli/src/main.rs`, its arms in `crates/campion-bench/src/main.rs`, the facade feature in `crates/campion/Cargo.toml`, and the module checks in `crates/campion/tests/registry.rs`. Read Crescenzi et al. from the brief's sources: on a `Graph`, iFUB from a 4-Sweep start, with start nodes chosen by the brief's "Determinism" rule. Follow "Graph semantics" in the brief: a disconnected graph and an empty graph give typed errors. Distances use BFS on the simple-graph view from `simple-view`. The allocation-free BFS workspace is shared by later measures and other families, so it goes in `campion_graph::traversal`, as ADR 0014 places shared pieces. Digraphs and weighted distances were split into `network-022` on 2026-11-14 to keep this tracer small. The oracle at `campion_network::brute_force` derives every distance measure from an all-pairs matrix by Floyd-Warshall, with an experimental registry entry `network.brute_force`, as `path-search.brute_force` has. The solver is `network.diameter`, registered at experimental when it lands (registry rule of 2026-11-14); its recorded cost is the diameter, narrowed to `i64` by a checked conversion, and its certificate the witness pair. Adapters read the files `campion-graph` reads, through the dispatch `network-formats` added. Extend `benchmarks/crosscheck.py` to `benchmarks/network-*.toml` and `campion network` commands.

## Boundaries

- `crates/campion-network/Cargo.toml` has `publish = false`, which only `promote-network` removes.
- Add each crate feature only when it has content: `runner` now, and `generators` with the first generator.

## Done when

- [x] The diameter agrees with the oracle on small generated graphs, including graphs with self-loops and parallel edges.
- [x] A disconnected graph and an empty graph each give their typed error.
- [x] On a `Graph`, a checker confirms the witness pair's distance with one search and replays the bound log to confirm that no pair is farther apart, and it rejects a tampered witness and a tampered bound.
- [x] Start nodes and scan orders follow the brief's "Determinism" rule, and a property test shows that relabelling nodes leaves the diameter exactly unchanged.
- [x] The BFS workspace is in `campion_graph::traversal` and repeats a solve without allocating, shown by a test with a counting allocator.
- [x] `campion network diameter` works on a file. An adapter, `benchmarks/network-diameter.toml` meeting "Benchmarks" in the `graph` [brief](../../graph/brief.md), and `docs/algorithms/network-diameter.md` exist.
- [x] `campion::network` reaches the crate with its feature on, the facade keeps it out of the defaults until promotion, and the registry test covers `network.brute_force` and `network.diameter`.
- [x] `just crosscheck` compares the diameter with NetworkX's `diameter` on the manifest's instances, with no mismatch.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/network-diameter.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-network`.
- Run `just crosscheck`.

## Result

Add campion-network with the exact unweighted iFUB diameter from a 4-Sweep start, a witness and bound-log checker, a Floyd-Warshall oracle, a shared allocation-free BFS workspace in campion_graph::traversal, the campion network diameter command, a bench adapter, a manifest, a NetworkX crosscheck and a documentation page.

Validation:

- just rust passed: fmt, clippy -D warnings, all tests including oracle proptests, typed errors, checker tampering and allocation tests, and docs
- just bench benchmarks/network-diameter.toml ran all 3 instances with no contradiction
- just crosscheck reported 0 mismatches; network-diameter agrees with NetworkX on all three instances
- git diff --check clean; ruff format and ruff check pass on benchmarks/crosscheck.py
