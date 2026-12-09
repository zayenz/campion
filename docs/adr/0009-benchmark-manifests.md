# 0009. Benchmark manifests and campion-bench

## Status

Accepted, 2026-11-04.

## Context

Solvers must be benchmarked reproducibly on standard instance sets without
committing large corpora ([Benchmarking](../testing-and-benchmarking.md#benchmarking)).

## Decision

Microbenchmarks use divan in each crate's `benches/`. Solver benchmarks run
through the unpublished `campion-bench` over instance sets declared in TOML
manifests, giving the id of the one solver that runs the set, each instance's
source, checksum and known optimum or best bound, and one time limit and an
optional node limit for the set.

The `solver` field is required, and `campion-bench` refuses a missing or unknown
id before it fetches anything. It holds the id that run records show, such as
`pbqp.brute_force`, and `campion-bench` maps it to an adapter in one `match`, so
comparing solvers takes one manifest per solver.

A source is a URL, which `curl` fetches, or a generator with its parameters
and seed. A checksum covers the file as fetched or generated, before
decompression, so it can be checked before anything reads the file and it
matches what an upstream publishes. A run record's `sha256` covers the
decompressed bytes instead. A generated entry's checksum pins both the
generator's stream and the format writer's output, so a change to either must
update the manifests and their known values in the same commit, and earlier
results are then not comparable.

Known values are decimal strings holding the real cost, because a TOML float
would round them. `best_bound` is the cost of the best known solution, which is
an upper bound on the optimum of a minimising family.

Instances are fetched or materialised into a local cache, `target/bench-cache`
by default, and never committed, apart from tiny test instances. Results are
JSON lines, compared between commits. Each line nests the run record in a
wrapper with the entry's name, its known value, any contradiction, the commit
and the hardware. Results are evidence and are not committed either, because a
certificate per line makes them large: a documentation page states the measured
figures and their commit. Benchmarks are not part of ordinary CI.

## Consequences

The repository stays small and benchmark sets are reproducible. A source
disappearing from the web needs a mirror.

## Alternatives considered

A separate instances repository with Git LFS, and microbenchmarks only.

A Rust HTTP client instead of `curl`. ureq's default TLS is rustls with ring,
which is a C and assembly build, its native-tls feature needs a system TLS
library, and a client without TLS cannot fetch https.
