+++
schema_version = 1
id = "scheduling-037"
key = "taillard-generator"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-036"]
+++
# Reproduce Taillard's instances from their seeds

## Outcome

A seeded generator reproduces Taillard's flow-shop and job-shop instances from his published seeds, checked against the published files, and `benchmarks/shop-neh-taillard.toml` runs NEH on the generated flow-shop set with current best bounds.

## Context

Read "Fetch-only sources" in the brief: generating from the seeds avoids redistributing the files. The generator and seeds are in Taillard, "Benchmarks for basic scheduling problems", EJOR 64 (1993), which the brief does not list yet; add it to the brief's sources. CI does not fetch, so the full comparison with the published files is an opt-in recipe, like `just crosscheck`. A unit test pins a digest of several generated instances so that CI catches a change to the stream. Add a generator `Source` variant to `crates/campion-bench/src`. Take the best bounds from a current table cited in the manifest header.

## Done when

- [x] An opt-in `just` recipe fetches Taillard's published flow-shop and job-shop files and shows that every generated instance equals the published one.
- [x] A unit test pins a digest of several generated instances of each kind.
- [x] `benchmarks/shop-neh-taillard.toml` covers the generated flow-shop set with `best_bound` values, or `known.optimum` where proven, cites their source and date, and runs through `campion-bench` with no contradiction.

## Validation

- Run `just rust`.
- Run the opt-in comparison recipe.
- Run `just bench` on `benchmarks/shop-neh-taillard.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-shop`.

## Result

generators::taillard rebuilds Taillard's 120 flow shops and 80 job shops from their seeds, and just crosscheck-taillard compares them with his published files, which are fetched and never committed. benchmarks/shop-neh-taillard.toml runs NEH on the flow shops against 108 proven optima and 12 best known values.

Validation:

- just rust passed before the rebase; on the current main, workspace clippy, docs and 267 shop and bench tests passed
- just crosscheck-taillard: 120 of 120 flow shops and 80 of 80 job shops equal the published ones
- Independent verifier: PASS; its own generator matched all 200, and it checked all 120 known values against their sources
