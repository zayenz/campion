+++
schema_version = 1
id = "scheduling-042"
key = "shifting-bottleneck-benchmarks"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-041", "scheduling-040"]
+++
# Benchmark shifting bottleneck on JSPLIB, Taillard and DMU instances

## Outcome

Manifests run `shop.shifting_bottleneck` on the same public and generated sets as the tabu-search manifests, with the same best bounds and the same time limits and node budgets, and the shifting-bottleneck page compares the two solvers' deviations and times.

## Context

Reuse the instance entries, checksums, sources and values of the `benchmarks/shop-tabu-search-<set>.toml` manifests from `jsplib-manifests`. A manifest names one solver, so each set needs its own shifting-bottleneck manifest. Keep the fetch-only rule and cite the same sources and date.

## Done when

- [x] Manifests named `benchmarks/shop-shifting-bottleneck-<set>.toml` cover the same instances as the tabu-search manifests, with the same checksums and values.
- [x] The manifests use the tabu-search manifests' time limits and node budgets.
- [x] Each manifest runs through `campion-bench` with no contradiction, and the shifting-bottleneck page compares its deviation from the best bounds and its time with tabu search's on each set.

## Validation

- Run `just rust`.
- Run `just bench` on each new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to scheduling-057.

## Result

Three manifests run shop.shifting_bottleneck on the tabu-search manifests' 242 public job shops and limits. Mean deviation 6.46%, 16.20% and 9.43% against tabu search's 3.77%, 11.45% and 3.85%, in about a hundredth to a sixtieth of the time; the node limit stops 14 large instances at the starting schedule.

Validation:

- just rust: exit 0
- just bench on each manifest, three rounds interleaved with tabu search: no contradiction, same outcomes in every round
- Independent verifier: PASS; every published figure recomputed and 24 runs reproduced exactly
