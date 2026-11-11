+++
schema_version = 1
id = "scheduling-040"
key = "jsplib-manifests"
area = "scheduling"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-039", "scheduling-037"]
+++
# Benchmark tabu search on JSPLIB, Taillard and DMU instances

## Outcome

Manifests run `shop.tabu_search` on the classic JSPLIB sets, the DMU set and the generated Taillard job-shop set, with current best bounds.

## Context

Read "Fetch-only sources" in the brief. JSPLIB (https://github.com/tamy0612/JSPLIB) has no licence, so pin raw URLs at a commit, as `benchmarks/pbqp-public.toml` does, and never commit the files. Taillard's job-shop instances come from `taillard-generator` instead. JSPLIB's bounds are stale. Take the Taillard and DMU values from https://optimizizer.com/TA.php, and the other sets' values from a cited current table. Record `known.optimum` where it is proven, `best_bound` otherwise, and the date in each header.

## Done when

- [ ] Manifests named `benchmarks/shop-tabu-search-<set>.toml` pin the instances by checksum, cite their sources and the date, and state the fetch-only rule.
- [ ] Each manifest runs through `campion-bench` with no contradiction.

## Validation

- Run `just rust`.
- Run `just bench` on each new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-shop`.
