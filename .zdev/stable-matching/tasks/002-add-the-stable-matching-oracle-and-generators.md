+++
schema_version = 1
id = "stable-matching-002"
key = "oracle"
area = "stable-matching"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["stable-matching-001"]
+++
# Add the stable matching oracle and generators

## Outcome

`campion_stable_matching::brute_force` enumerates every stable matching of a small instance, and seeded generators give marriage, hospitals/residents and roommates instances.

## Context

The oracle enumerates matchings and keeps those that the checker from `model` accepts, so it rests on the checker. Later tasks take the proposer-best, the egalitarian and the minimum-weight matching from its set, and learn from it whether any stable matching exists. Follow `campion_path_search::brute_force` for the module's place, its adapter and its experimental registry entry; this one is `stable.brute_force`. In `algorithms.toml` its family is `stable-matching`, as the registry test maps a family to its crate, while the ids use the `stable.` prefix the brief settles. Generators sit behind the `generators` feature: uniform random complete and incomplete lists with symmetric acceptability, capacities, and roommates instances, among which small ones without a stable matching must occur. The brief's synthetic sources (Boehmer et al.'s cultures, Siala's perturbed instances) are later benchmark work.

## Done when

- [x] On hand-made instances from the literature with known sets of stable matchings, the oracle finds exactly those sets.
- [x] Every matching the oracle returns on small generated instances passes the checker.
- [x] The generators are deterministic for a seed and give symmetric acceptability, and small generated roommates instances include some without a stable matching.
- [x] `stable.brute_force` has an adapter and an experimental entry in `algorithms.toml`, and its module is checked in `crates/campion/tests/registry.rs`.

## Validation

- Run `just rust`.

## Result

Added the brute-force stable matching oracle for two-sided (marriage/hospitals) and roommates instances, deterministic instance generators, and the stable.brute_force registry adapter, with literature-instance and generated-instance tests.

Validation:

- just rust passed: fmt check, clippy -D warnings, workspace tests including new oracle, generator and runner tests, doctests, doc build
- clippy on campion-stable-matching with --no-default-features --features generators passed
