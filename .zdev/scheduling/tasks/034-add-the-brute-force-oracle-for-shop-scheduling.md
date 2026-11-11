+++
schema_version = 1
id = "scheduling-034"
key = "shop-oracle"
area = "scheduling"
status = "open"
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

- [ ] The oracle returns the optimum on hand-solved flow-, job- and open-shop fixtures.
- [ ] It refuses instances above its limit, and stopping on a limit never reports `Optimal`.
- [ ] A property test shows that permuting the input order of the jobs leaves the optimum unchanged.
- [ ] `algorithms.toml` has an experimental `shop.brute_force` entry, and the registry test passes.
- [ ] The adapter refuses the two-instance fixture from `shop-formats` with a typed error.

## Validation

- Run `just rust`.
