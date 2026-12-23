+++
schema_version = 1
id = "pbqp-139"
key = "pbqp-config-to-options"
area = "pbqp"
status = "done"
complexity = "routine"
afk = true
priority = "low"
blocked_by = []
+++
# Document `Config` as PBQP's name for preset configurations

## Outcome

`docs/conventions.md` states that `campion_pbqp::heuristic::Config` and `exact::Config` keep the name `Config` because they name preset configurations with registry ids and a text form, and no longer lists them as a known deviation. No type is renamed.

## Context

`docs/conventions.md` ("Known deviations", settings naming) lists PBQP's `Config` beside the network family's `PageRankOptions`, `KatzOptions`, `EigenvectorOptions` and `HitsOptions` as departures from the workspace `Options` convention. Decided 2026-12-12 after the external review: PBQP keeps `Config`. Its values are named, pre-instantiated configurations (`exact::Config::DFS_BAB_WDEG_EDAC` and the others in `exact::Config::NAMED`, reached by `Config::id` and `Config::from_id`), exposed under that name in Python and C++ preview bindings, and pbqp-106 gives them a text form. `local_search`, `lns` and `fusion` also have `Config` types that configure registered solver ids (`local_search::Method::id`, `pbqp.lns`, `pbqp.fusion`) and follow the same rule; `heuristic::beam::Config` configures beam RN, which has no id of its own, so the docs either cover it as part of the heuristic family or list it as a remaining deviation. A rename would churn the Rust API, both bindings, the generated headers and the docs without changing behaviour. Reducing the duplicated settings wiring is pbqp-106's job, not this task's.

## Boundaries

- Documentation only: no rename, no ADR, no binding change.
- Leave the network family's `Options` deviation as it is; it belongs to that family.

## Done when

- [x] `docs/conventions.md` states the rule: a family whose settings values are named preset configurations with registry ids may call the type `Config`, as `campion-pbqp`'s `Config` types do; other settings types use `Options`.
- [x] The "Known deviations" list no longer names PBQP's `Config`.

## Validation

- Run `git diff --check`.

## Result

docs/conventions.md states when a family may call its settings type Config and covers every campion-pbqp Config type. The task context said that beam RN has no id; it is registered as pbqp.rn_beam, so the rule covers it and no deviation remains.

Validation:

- independent verifier PASS after one correction (beam RN's id)
- git diff --check: clean
