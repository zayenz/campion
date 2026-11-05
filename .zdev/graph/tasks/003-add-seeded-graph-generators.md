+++
schema_version = 1
id = "graph-003"
key = "generators"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["graph-002"]
+++
# Add seeded graph generators

## Outcome

A `generators` feature gives deterministic graphs and weights for tests and benchmarks.

## Context

Follow `crates/campion-pbqp/src/generators.rs`: generators carry their own small random number generator, so a seed gives the same instance on every platform and release. Benchmark manifests pin the output by checksum. See "Generators" in [algorithm-catalogue.md](../background/algorithm-catalogue.md); take only the sparse families named here, and leave k-trees and stress families for later.

## Done when

- [x] Path, cycle, star, complete, grid and random tree generators exist, with G(n, m) for undirected and directed graphs, a random bipartite graph with its `Sides`, and a random DAG.
- [x] A weight generator fills a slice with seeded `i64` values in a given range.
- [x] The same parameters and seed give an identical graph, and a test pins one output exactly.

## Validation

- Run `just rust`.

## Result

Added an opt-in generators feature with seeded deterministic graph families, G(n, m), random bipartite graphs with Sides, random DAGs and an i64 weight filler.

Validation:

- just rust exit 0 (independent verifier)
- just check exit 0 (independent verifier)
- just msrv exit 0 (independent verifier)
- feature-off build, git diff --check and zdev check graph exit 0
