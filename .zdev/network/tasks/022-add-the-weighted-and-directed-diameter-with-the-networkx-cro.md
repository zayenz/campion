+++
schema_version = 1
id = "network-022"
key = "weighted-directed-diameter"
area = "network"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["network-005"]
+++
# Add the weighted and directed diameter with the NetworkX cross-check

## Outcome

`campion network diameter` handles weighted graphs and digraphs.

## Context

Split from `network-005`, which now delivers the crate with the unweighted diameter on a `Graph` and the `benchmarks/crosscheck.py` extension to network manifests. Follow "Graph semantics" in the [brief](../brief.md): a `Digraph` needs strong connectivity and takes the largest out-eccentricity by exact search from every node, with no iFUB. Weighted distances use `DijkstraWorkspace` from `campion-path-search` over the cheapest parallel edge and accept strictly positive finite integer weights only. `network-006` to `network-008` reuse the weighted distances and typed weight errors, so they wait on this task. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Done when

- [x] The diameter agrees with the oracle on small generated strongly connected digraphs and on weighted graphs, including graphs with self-loops and parallel edges.
- [x] A digraph that is not strongly connected gives its typed error, and a zero, negative or infinite weight with `--weighted` gives a typed error.
- [x] `campion network diameter --weighted` works on a file; `benchmarks/network-diameter-weighted.toml` selects weighted mode through an entry option, following "Options" under Benchmarking in `docs/architecture.md`, and holds at least one digraph; the documentation page covers both cases.
- [x] `just crosscheck` compares the weighted and directed diameters with NetworkX on that manifest's instances, with no mismatch.

## Validation

- Run `just rust`.
- Run `just crosscheck`.

## Result

campion network diameter handles weighted graphs (Dijkstra over the cheapest parallel edge, typed weight errors) and strongly connected digraphs (exact search from every node), with CLI --weighted, a weighted benchmark manifest and a NetworkX crosscheck.

Validation:

- just rust passed
- just crosscheck passed with 0 mismatches
- git diff --check clean
