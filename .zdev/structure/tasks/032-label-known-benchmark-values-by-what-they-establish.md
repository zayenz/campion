+++
schema_version = 1
id = "structure-032"
key = "known-value-kinds"
area = "structure"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Label known benchmark values by what they establish

## Outcome

Manifests and bench reports distinguish a proven optimum, the best known feasible cost and a regression value that the same solver produced, and no manifest presents a self-generated value as a proven optimum.

## Context

ADR 0009 (`docs/adr/0009-benchmark-manifests.md`, around line 35) defines `best_bound` as the cost of the best known solution, an upper bound on the optimum when minimising. A solver's own bound runs the other way, so the name misleads. `crates/campion-bench/src/known.rs` has two kinds, `Optimum` and `BestBound`, and checks a run against either for contradictions.

Some manifests record a solver's own output as `optimum`: `benchmarks/network-pagerank.toml` records PageRank iteration counts ("The known iteration counts are the solver's own, so they catch regressions"), and `benchmarks/clustering-dbscan-plane.toml` records noise counts of DBSCAN's own runs. Those are regression values, not proven optima. `crates/campion-bench/src/manifest.rs` already allows an entry with no known value.

Decided 2026-12-12 after the external review: reports call `best_bound` the "best known feasible" cost, and the old key stays readable; a regression value produced by the same solver gets its own label, and a change in it is reported as a changed regression value, not as a contradiction of optimality; where no independent optimum exists, prefer no known value and a checked solution to a fictitious optimum.

## Boundaries

- Existing manifests keep parsing; renaming is by a new key or alias, not by breaking `best_bound`.
- Do not rerun benchmarks or change solver code.

## Done when

- [ ] `campion-bench` reads a regression kind for known values, compares a run with it for equality only, and reports a difference without calling it a contradiction of optimality; a test covers this.
- [ ] `best_bound` still parses, and reports and the run-record wrapper describe it as the best known feasible cost; ADR 0009 states the three kinds and their meaning.
- [ ] Every manifest whose comments say the known values are the solver's own uses the regression kind or drops the value, and the documentation pages that cite those values say so.

## Validation

- `cargo test -p campion-bench --locked`
- `just rust`
