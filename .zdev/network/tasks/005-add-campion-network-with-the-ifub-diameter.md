+++
schema_version = 1
id = "network-005"
key = "network-crate"
area = "network"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["network-001", "network-003"]
+++
# Add campion-network with the iFUB diameter

## Outcome

A new family crate, `campion-network`, gives the exact diameter of a graph by iFUB, unweighted and weighted, with a witness, an independent checker, `campion network diameter`, a manifest and a documentation page.

## Context

This is the crate's tracer. Read the [brief](../brief.md), "Settled decisions" in the `graph` [brief](../../graph/brief.md), and "Family crates" and "Maturity" in `docs/architecture.md`, then copy how `path-search-001` created `campion-path-search`: its `Cargo.toml` and `src/runner.rs`, its subcommand in `crates/campion-cli/src/main.rs`, its arms in `crates/campion-bench/src/main.rs`, the facade feature in `crates/campion/Cargo.toml`, and the module checks in `crates/campion/tests/registry.rs`. Read Crescenzi et al. from the brief's sources: on a `Graph`, iFUB from a 4-Sweep start, with start nodes chosen by the brief's "Determinism" rule. Follow "Graph semantics" in the brief: a `Digraph` needs strong connectivity and takes the largest out-eccentricity by exact search from every node, with no iFUB; a disconnected or not strongly connected graph, and an empty graph, give typed errors. Unweighted distances use BFS on the simple-graph view from `simple-view`; weighted distances use `DijkstraWorkspace` from `campion-path-search`, over the cheapest parallel edge, and accept strictly positive finite integer weights only (zero, negative or infinite weights give a typed error), as for closeness. The oracle at `campion_network::brute_force` derives every distance measure from an all-pairs matrix by Floyd-Warshall, with an experimental registry entry `network.brute_force`, as `path-search.brute_force` has. The solver is `network.diameter`; its recorded cost is the diameter, narrowed to `i64` by a checked conversion, and its certificate the witness pair. Adapters read the files `campion-graph` reads, through the dispatch `network-formats` added. Extend `benchmarks/crosscheck.py` to `benchmarks/network-*.toml` and `campion network` commands.

## Boundaries

- `crates/campion-network/Cargo.toml` has `publish = false`, which only `promote-network` removes.
- Add each crate feature only when it has content: `runner` now, and `generators` with the first generator.

## Done when

- [ ] The diameter agrees with the oracle on small generated graphs and strongly connected digraphs, unweighted and weighted, including graphs with self-loops and parallel edges.
- [ ] A disconnected graph, a digraph that is not strongly connected and an empty graph each give their typed error.
- [ ] On a `Graph`, a checker confirms the witness pair's distance with one search and replays the bound log to confirm that no pair is farther apart, and it rejects a tampered witness and a tampered bound.
- [ ] Start nodes and scan orders follow the brief's "Determinism" rule, and a property test shows that relabelling nodes leaves the diameter exactly unchanged.
- [ ] The search workspace repeats a solve without allocating, shown by a test with a counting allocator.
- [ ] `campion network diameter` works on a file, with `--weighted`. An adapter, `benchmarks/network-diameter.toml` meeting "Benchmarks" in the `graph` [brief](../../graph/brief.md), and `docs/algorithms/network-diameter.md` exist.
- [ ] `campion::network` reaches the crate with its feature on, the facade keeps it out of the defaults until promotion, and the registry test covers `network.brute_force`.
- [ ] `just crosscheck` compares the diameter with NetworkX's `diameter` on the manifest's instances, with no mismatch.
- [ ] A zero, negative or infinite weight with `--weighted` gives a typed error.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/network-diameter.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-network`.
- Run `just crosscheck`.
