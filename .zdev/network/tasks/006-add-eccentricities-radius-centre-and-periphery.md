+++
schema_version = 1
id = "network-006"
key = "eccentricities"
area = "network"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["network-005", "network-022"]
+++
# Add eccentricities, radius, centre and periphery

## Outcome

`campion-network` gives every node's eccentricity by Takes-Kosters bounding, and the radius, centre and periphery, unweighted and weighted, through `network.eccentricity` with a command, a manifest and a page.

## Context

Read Takes and Kosters from the [brief](../brief.md)'s sources; NetworkX's `extrema_bounding` is the reference form. Reuse the distance workspaces, the weight domain and the start-node rule that `network-crate` set, and follow "Graph semantics" in the brief: Takes-Kosters on a `Graph`; on a strongly connected `Digraph`, out-eccentricities by exact search from every node; a typed error for a disconnected or not strongly connected graph; a typed error for the radius of an empty graph, and empty eccentricities, centre and periphery. The largest eccentricity and the iFUB diameter are two algorithms for one value, so tests compare them, as preview's cross-check asks. The recorded cost is the diameter and the certificate each node's eccentricity. Follow the registered path `network-crate` set: adapter, `campion network` command with a CLI test, bench arm, manifest with its test, page and a `benchmarks/crosscheck.py` arm. Apply "Recorded cost" in the brief: the summary is narrowed to `i64` by a checked conversion, an overflow is an error, and the full result stays in the library result. The registry entry and the measured figures belong to `promote-network`.

## Done when

- [x] Eccentricities, radius, centre and periphery agree with the oracle on small generated graphs and strongly connected digraphs, unweighted and weighted, including self-loops and parallel edges.
- [x] Disconnected, not strongly connected and empty inputs give the typed errors or empty results the brief names.
- [x] The largest eccentricity equals the iFUB diameter on generated graphs.
- [x] A property test shows that relabelling nodes permutes the eccentricities exactly.
- [x] The workspace repeats a solve without allocating, shown by a test with a counting allocator.
- [x] `campion network eccentricity` works on a file, with `--weighted`. An adapter, `benchmarks/network-eccentricity.toml` and `docs/algorithms/network-eccentricity.md` exist.
- [x] `just crosscheck` compares eccentricities with NetworkX's `eccentricity`, with no mismatch.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/network-eccentricity.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-network`.
- Run `just crosscheck`.

## Result

Add eccentricities, radius, centre and periphery by Takes-Kosters bounding on graphs and exact search on strongly connected digraphs, with the network.eccentricity adapter, CLI command, bench manifest, crosscheck arm and page.

Validation:

- just rust passed: fmt, clippy -D warnings, workspace tests, feature checks and docs
- just bench benchmarks/network-eccentricity.toml: all 9 entries optimal and match known optima
- just crosscheck passed: 9 network-eccentricity checks agree with NetworkX, 0 mismatches
