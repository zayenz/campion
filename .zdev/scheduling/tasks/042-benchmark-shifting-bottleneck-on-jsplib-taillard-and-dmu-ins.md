+++
schema_version = 1
id = "scheduling-042"
key = "shifting-bottleneck-benchmarks"
area = "scheduling"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-041", "scheduling-040"]
+++
# Benchmark shifting bottleneck on JSPLIB, Taillard and DMU instances

## Outcome

Manifests run `shop.shifting_bottleneck` on the same public and generated sets as the tabu-search manifests, with the same best bounds.

## Context

Reuse the instance entries, checksums, sources and values of the `benchmarks/shop-tabu-search-<set>.toml` manifests from `jsplib-manifests`. A manifest names one solver, so each set needs its own shifting-bottleneck manifest. Keep the fetch-only rule and cite the same sources and date.

## Done when

- [ ] Manifests named `benchmarks/shop-shifting-bottleneck-<set>.toml` cover the same instances as the tabu-search manifests, with the same checksums and values.
- [ ] Each manifest runs through `campion-bench` with no contradiction.

## Validation

- Run `just rust`.
- Run `just bench` on each new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-shop`.
