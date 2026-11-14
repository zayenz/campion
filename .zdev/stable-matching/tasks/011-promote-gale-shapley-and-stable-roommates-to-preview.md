+++
schema_version = 1
id = "stable-matching-011"
key = "promote-marriage-roommates"
area = "stable-matching"
status = "done"
complexity = "routine"
afk = true
priority = "high"
blocked_by = []
+++
# Promote Gale-Shapley and stable roommates to preview

## Outcome

`stable.gale_shapley` and `stable.roommates` are preview algorithms with recorded results, and `campion-stable-matching` is published with the facade.

## Context

Both solvers are done with manifests `benchmarks/stable-matching-gale-shapley.toml` and `benchmarks/stable-matching-roommates.toml` and documentation pages, but `stable-matching-007` promoted them together with the optimal solver of the advanced `stable-matching-006`. It now promotes only `stable.optimal`. Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `path-search-006` did this. Run each manifest from a clean checkout, writing the output to `target/`; results are not committed. If a gate is not met, fix the gap or report it, rather than lowering the gate. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Done when

- [x] A clean run of both manifests gives lines with `dirty` false and no contradiction.
- [x] `stable.gale_shapley` and `stable.roommates` have preview entries in `algorithms.toml`, and the registry test passes.
- [x] `campion-stable-matching` is in the facade's default features, `publish = false` is gone from its `Cargo.toml`, and both pages state the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check stable-matching`.

## Result

Promoted stable.gale_shapley and stable.roommates to preview with recorded clean benchmark figures, published campion-stable-matching and added it to the facade's default features

Validation:

- just rust passed
- zdev check stable-matching passed
- git diff --check passed
