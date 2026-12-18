+++
schema_version = 1
id = "path-search-030"
key = "formats-deviation"
area = "path-search"
status = "done"
complexity = "routine"
afk = true
priority = "low"
blocked_by = []
+++
# Record path-search's opt-in formats feature as a known deviation

## Outcome

`docs/conventions.md` lists `campion-path-search`'s opt-in `formats` feature under "Known deviations" with its reason, and the crate's `Cargo.toml` says why `formats` is not a default.

## Context

`docs/conventions.md` ("Cargo features") says a family's `formats` feature is on by default. `crates/campion-path-search/Cargo.toml` declares `formats` and `runner` with no `default`. `campion-flow`, `campion-project-scheduling` and `campion-network` depend on `campion-path-search` with default features, and `campion-clustering` reaches it through its own `formats`; making `formats` a default would pull Iris and `campion-graph/formats` into all of them. The path-search brief keeps the lean default (decided 2026-12-12 after the external review, section 8B); changing it needs those consumers to disable defaults first.

## Boundaries

- Documentation and a Cargo.toml comment only; no feature or dependency changes.

## Done when

- [x] The "Known deviations" list in `docs/conventions.md` names the opt-in `formats` feature of `campion-path-search` and the reason.
- [x] A comment in `crates/campion-path-search/Cargo.toml` above `[features]` gives the same reason in one or two lines.

## Validation

- Run `git diff --check`.
- Run `cargo check -p campion-path-search --locked`.

## Result

docs/conventions.md lists path-search's opt-in formats under Known deviations: flow, project-scheduling, network, the campion facade and the Python and C++ bindings use its default features, so a default formats would pull Iris and campion-graph/formats into each; a Cargo.toml comment above [features] gives the reason.

Validation:

- git diff --check; cargo check -p campion-path-search; independent verifier pass after one correction
