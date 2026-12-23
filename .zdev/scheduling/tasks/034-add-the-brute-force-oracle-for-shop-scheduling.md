+++
schema_version = 1
id = "scheduling-034"
key = "shop-oracle"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-033"]
+++
# Add the brute-force oracle for shop scheduling

## Outcome

`campion_shop_scheduling::brute_force` finds the optimal makespan of small shop instances by enumerating machine orders, and job orders in an open shop. It has an adapter and an experimental registry entry, `shop.brute_force`.

## Context

Read "Brute-force oracles" in the brief. Skip orders that close a cycle. This task adds the family's `runner` module. Follow `campion_path_search::brute_force` and its registry entry, and add the module to the checked paths in `crates/campion/tests/registry.rs`. As in `pbqp-003`, it honours `Limits` and refuses instances above a stated size.

## Done when

- [x] The oracle returns the optimum on hand-solved flow-, job- and open-shop fixtures.
- [x] It refuses instances above its limit, and stopping on a limit never reports `Optimal`.
- [x] A property test shows that permuting the input order of the jobs leaves the optimum unchanged.
- [x] `algorithms.toml` has an experimental `shop.brute_force` entry, and the registry test passes.
- [x] The adapter refuses the two-instance fixture from `shop-formats` with a typed error.

## Validation

- Run `just rust`.

## Result

Added campion_shop_scheduling::brute_force, which enumerates the acyclic selections of flow, job and open shops of at most 2^22 selections, the shop.brute_force runner adapter with node limits, and its experimental registry entry.

Validation:

- just rust passed before the final rebase
- cargo test, clippy and docs for campion-shop-scheduling and campion tests and clippy passed on current main
- Independent verifier: PASS; optimum and node count equal an independent search on 3,000 random shops
