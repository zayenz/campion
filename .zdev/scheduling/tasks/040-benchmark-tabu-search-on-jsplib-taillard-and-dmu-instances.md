+++
schema_version = 1
id = "scheduling-040"
key = "jsplib-manifests"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-039", "scheduling-037"]
+++
# Benchmark tabu search on JSPLIB, Taillard and DMU instances

## Outcome

Manifests run `shop.tabu_search` on the classic JSPLIB sets, the DMU set and the generated Taillard job-shop set, with current best bounds.

## Context

Read "Fetch-only sources" in the brief. JSPLIB (https://github.com/tamy0612/JSPLIB) has no licence, so pin raw URLs at a commit, as `benchmarks/pbqp-public.toml` does, and never commit the files. Taillard's job-shop instances come from `taillard-generator` instead. JSPLIB's bounds are stale. Take the Taillard and DMU values from https://optimizizer.com/TA.php, and the other sets' values from a cited current table. Record `known.optimum` where it is proven, `best_bound` otherwise, and the date in each header. Tabu search started from Giffler-Thompson is the job-shop baseline, so each manifest states one time limit and one node budget per instance; `shifting-bottleneck-benchmarks` (`scheduling-042`) reuses them for a like-for-like comparison.

## Done when

- [x] Manifests named `benchmarks/shop-tabu-search-<set>.toml` pin the instances by checksum, cite their sources and the date, state the fetch-only rule, and set a time limit and a node budget.
- [x] Each manifest runs through `campion-bench` with no contradiction.

## Validation

- Run `just rust`.
- Run `just bench` on each new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to scheduling-057.

## Result

Three manifests run shop.tabu_search on 242 public job shops with 10,000 iterations and a 300-second guard, with current bounds checked against two sources; mean deviation from the best known 3.77% (JSPLIB), 11.45% (DMU) and 3.85% (Taillard), measured under load.

Validation:

- just rust: exit 0 before the rebase; cargo test -p campion-bench: 179 passed after it
- just bench on each manifest: 82, 80 and 80 runs finished with no contradiction
- Independent verifier: all 242 known values, 162 checksums and the summary figures recomputed; its corrections to dates and one doc sentence applied
