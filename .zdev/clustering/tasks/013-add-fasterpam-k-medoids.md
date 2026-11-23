+++
schema_version = 1
id = "clustering-013"
key = "fasterpam"
area = "clustering"
status = "done"
complexity = "advanced"
afk = true
blocked_by = ["clustering-012"]
+++
# Add FasterPAM k-medoids

## Outcome

`clustering.fasterpam` gives k-medoids from BUILD or random initialisation, checked against a brute-force oracle and recorded against Beasley's known optima for pmed1–pmed40.

## Context

Read the "k-medoids" item in the [brief](../brief.md). FasterPAM and BUILD are in Schubert and Rousseeuw, Information Systems 101 (2021); the reference implementation is the `kmedoids` Rust crate (https://github.com/kno10/rust-kmedoids), useful for reading, not as a dependency. Extend the oracle to every set of k medoids and add a checker for the medoid objective. p is read from a pmed file, and an `options` k overrides it. The command is `campion clustering kmedoids`, taking a pmed file or a points file. Beasley's optima are listed on the OR-Library p-median page.

## Done when

- [x] FasterPAM's cost is never below the oracle's optimum on small generated matrices with `i64` and `f64` costs, and is accepted by the checker.
- [x] Without an active limit, no single medoid/non-medoid swap improves the returned cost; a hand-computed instance checks BUILD's choices; both BUILD and random initialisation are exercised.
- [x] The checker rejects a wrong cost, a repeated medoid and a medoid index out of range; an already-expired time limit returns a checker-accepted `Feasible` result.
- [x] `benchmarks/clustering-fasterpam.toml` holds pmed1–pmed40 with Beasley's optima and runs with no contradiction; the page exists and the registry test passes.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/clustering-fasterpam.toml`; a dirty-checkout warning is expected.

## Result

Add FasterPAM k-medoids with BUILD and random initialisation, a solution checker, a brute-force k-medoids oracle, runner and CLI entry points, an OR-Library pmed1-40 benchmark manifest and an experimental algorithms.toml entry.

Validation:

- just rust exited 0: fmt check, clippy -D warnings and all workspace tests including doc tests
- just bench benchmarks/clustering-fasterpam.toml exited 0: all 40 pmed runs feasible with costs at or above Beasley's optima, 16 at the optimum
- Independent verification passed against snapshot W91e51a96c1d13eea with no findings
