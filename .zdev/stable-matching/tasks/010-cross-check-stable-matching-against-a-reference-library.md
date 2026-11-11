+++
schema_version = 1
id = "stable-matching-010"
key = "tier2-crosscheck"
area = "stable-matching"
status = "open"
complexity = "standard"
afk = true
priority = "low"
blocked_by = ["stable-matching-003", "stable-matching-004"]
+++
# Cross-check stable matching against a reference library

## Outcome

An opt-in `just` recipe compares Gale-Shapley and stable roommates with a reference library on the stable-matching manifests' instances.

## Context

This is Tier 2 in `docs/architecture.md`, and the brief's "Testing" names matchingR "where practical". matchingR needs R, which the development machine lacked on 2026-11-11. The Python `matching` package covers stable marriage, hospitals/residents and roommates and would run under `uv` like the graph cross-check; check its licence and coverage first, use whichever reference is practical, and say which in the result. Compare the matchings for Gale-Shapley, which is unique for the proposing side, and existence and size for roommates. Drive Campion through `campion stable-matching <problem> <file> --json`. Validate that the reference supports each manifest entry before comparing, and fail on an unsupported entry rather than skip it; the Python `matching` package, for one, needs complete roommates lists. Extend `benchmarks/crosscheck.py` or add a sibling script and recipe, whichever stays simpler, and keep `uv.lock` tracked.

## Done when

- [ ] A `just` recipe runs the comparison and fails on any mismatch, and a passing run is reported in the task result.
- [ ] It covers every instance of `benchmarks/stable-matching-gale-shapley.toml` and `benchmarks/stable-matching-roommates.toml`.
- [ ] An entry the reference cannot take, such as a roommates instance with incomplete lists for a reference that needs complete ones, makes the recipe fail with a message naming it.
- [ ] Ordinary `just check` does not need the reference library.

## Validation

- Run the new `just` recipe.
- Run `just check`.
