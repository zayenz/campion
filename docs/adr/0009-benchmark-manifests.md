# 0009. Benchmark manifests and campion-bench

## Status

Accepted, 2026-11-04. Amended 2026-12-12 and 2026-12-23.

## Context

Solvers must be benchmarked reproducibly on standard instance sets without
committing large corpora ([Benchmarking](../testing-and-benchmarking.md#benchmarking)).

## Decision

Microbenchmarks use divan in each crate's `benches/`. Solver benchmarks run
through the unpublished `campion-bench` over instance sets declared in TOML
manifests, giving the id of the one solver that runs the set, each instance's
source, checksum and known value, and one time limit and an optional node
limit for the set.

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
would round them. Each value has one of three kinds, named by what it
establishes:

- `optimum` is a proven optimum from a source independent of the manifest's
  solver, such as a publication, an oracle or another solver. A run
  contradicts it by proving infeasibility, proving the cost unbounded (the
  evidence of an unbounded flow network), proving optimal a worse cost,
  finding a better cost, or proving a bound on the wrong side of it.
- `best_known` is the best known feasible cost: the cost of the best solution
  known, an upper bound on the optimum of a minimising problem and a lower
  bound on that of a maximising one. Reports call it the best known feasible
  cost. A run contradicts it as it does an optimum, except that finding a
  better cost is a new best. Manifests written before this kind was named use
  the key `best_bound`, which `campion-bench` still reads as `best_known`.
- `regression` is a cost that the manifest's own solver produced at an earlier
  commit, or any known value of a summary cost (amended 2026-12-23). It
  establishes nothing about the optimum, so a run is compared with
  it for equality only, and a difference is reported as a changed regression
  value, not as a contradiction.

A manifest never records a value that its own solver produced as an optimum,
even when a checker accepted the solver's certificate. Where no independent
optimum exists, the entry has a regression value or no known value, and its
manifest test checks the solution.

Instances are fetched or materialised into a local cache, `target/bench-cache`
by default, and never committed, apart from tiny test instances. Results are
JSON lines, compared between commits. Each line nests the run record in a
wrapper with the entry's name, its known value under its kind, any
contradiction, any changed regression value, the commit and the hardware.
`campion-bench` exits with status 3 when a result contradicts a known value or
changes a regression value. Results are evidence and are not committed either, because a
certificate per line makes them large: a documentation page states the measured
figures and their commit. Benchmarks are not part of ordinary CI.

### Amendment, 2026-12-23

A run record now says whether its cost is the problem's objective or a summary
of a result that has none, such as a component count, a sum of shortest
distances or an iteration count. A summary orders nothing, so it has no optimum
and no best known feasible cost. Every known value of a summary cost is
therefore a regression value, whatever its source: an oracle's result, a count
from NetworkX or SNAP, or the solver's own earlier result. `campion-bench`
refuses an `optimum` or `best_known` entry for a solver whose adapter declares
a summary cost, before it fetches anything. A summary record is never
`optimal`. A run that finds no solution still shows as a changed regression
value.

## Consequences

The repository stays small and benchmark sets are reproducible. A source
disappearing from the web needs a mirror.

## Alternatives considered

A separate instances repository with Git LFS, and microbenchmarks only.

A Rust HTTP client instead of `curl`. ureq's default TLS is rustls with ring,
which is a C and assembly build, its native-tls feature needs a system TLS
library, and a client without TLS cannot fetch https.
