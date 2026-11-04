# 0009. Benchmark manifests and campion-bench

## Status

Accepted, 2026-11-04.

## Context

Solvers must be benchmarked reproducibly on standard instance sets without
committing large corpora ([Benchmarking](../architecture.md#benchmarking)).

## Decision

Microbenchmarks use divan in each crate's `benches/`. Solver benchmarks run
through the unpublished `campion-bench` over instance sets declared in TOML
manifests, giving each instance's source URL, checksum and known optimum or
best bound. Instances are fetched into a local cache and never committed,
apart from tiny test instances. Results are JSON-lines run records, compared
between commits. Benchmarks are not part of ordinary CI.

## Consequences

The repository stays small and benchmark sets are reproducible. A source
disappearing from the web needs a mirror.

## Alternatives considered

A separate instances repository with Git LFS, and microbenchmarks only.
