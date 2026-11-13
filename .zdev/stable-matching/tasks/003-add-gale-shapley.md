+++
schema_version = 1
id = "stable-matching-003"
key = "gale-shapley"
area = "stable-matching"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["stable-matching-002"]
+++
# Add Gale-Shapley

## Outcome

Gale-Shapley gives the proposer-optimal stable matching for stable marriage and hospitals/residents. It is reached as `campion stable-matching two-sided`, with a manifest and a documentation page.

## Context

Read the brief's "Objective" and "Testing". Residents propose and hospitals receive with capacities, and marriage is the case of unit capacities. The property to test is proposer-optimality: the result equals the stable matching that every proposer weakly prefers among the oracle's. The recorded cost is the number of matched agents, which is the same in every stable matching of a two-sided instance, so a manifest's optimum does not depend on the solver. Follow the path `path-search-001` set for a crate's first solver: an adapter, a `campion stable-matching` subcommand in `crates/campion-cli`, a match arm in `crates/campion-bench/src/main.rs` and a `Source` variant in its `manifest.rs`, `benchmarks/stable-matching-gale-shapley.toml`, `docs/algorithms/stable-matching-gale-shapley.md`, and `campion::stable_matching` in the facade behind a feature that stays out of the defaults until promotion.

## Done when

- [x] The result equals the oracle's proposer-best stable matching on small generated marriage and hospitals/residents instances, with complete and incomplete lists, and every result passes the checker.
- [x] A property test shows that relabelling the agents relabels the matching and leaves its size unchanged.
- [x] `campion stable-matching two-sided` works on a file, and the manifest meets the `graph` brief's rule for manifests and runs through `campion-bench`.
- [x] The documentation page exists, and `campion::stable_matching` reaches the crate with its feature on.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/stable-matching-gale-shapley.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-stable`.

## Result

Added the linear-time Gale-Shapley solver for two-sided marriage and hospitals/residents instances, wired to 'campion stable-matching two-sided', the bench runner and manifest, the campion facade behind the stable-matching feature, and an algorithm page.

Validation:

- just rust passed: fmt check, clippy -D warnings, workspace tests and docs; oracle agreement on 600 generated instances and relabelling proptest pass
- just bench benchmarks/stable-matching-gale-shapley.toml passed: all 3 instances optimal, no contradictions
- git diff --check clean
