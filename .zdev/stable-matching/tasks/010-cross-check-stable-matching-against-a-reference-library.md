+++
schema_version = 1
id = "stable-matching-010"
key = "tier2-crosscheck"
area = "stable-matching"
status = "done"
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

**User decision, 2026-11-22.** The Python `matching` package needs complete roommates lists, and `roommates-8-1` and `roommates-5000-1` have incomplete ones. Split the manifest: move the incomplete-list roommates instances into their own manifest outside the cross-check's coverage, so the recipe can pass while still failing on any unsupported entry it is given. Incomplete lists stay covered by Campion's oracle tests and the bench. This task may change the manifest that `stable-matching-004` added and the bench and manifest tests that name it.

## Done when

- [x] A `just` recipe runs the comparison and fails on any mismatch, and a passing run is reported in the task result.
- [x] It covers every instance of `benchmarks/stable-matching-gale-shapley.toml` and `benchmarks/stable-matching-roommates.toml`. The roommates instances with incomplete lists move from that manifest into a separate manifest, such as `benchmarks/stable-matching-roommates-incomplete.toml`, which the bench still runs and the cross-check does not cover.
- [x] An entry the reference cannot take, such as a roommates instance with incomplete lists for a reference that needs complete ones, makes the recipe fail with a message naming it.
- [x] Ordinary `just check` does not need the reference library.

## Validation

- Run the new `just` recipe.
- Run `just check`.

## Result

just crosscheck-stable-matching compares Gale-Shapley and Stable Roommates with the matching library (resident-optimal HospitalResident, StableRoommates) on every instance it supports and fails on any mismatch or unsupported instance; the incomplete-list roommates instances move to their own manifest

Validation:

- just crosscheck-stable-matching passed with 0 failures on all four instances
- just check passed
- ruff format, ruff check and ty check passed on the new script; git diff --check clean
