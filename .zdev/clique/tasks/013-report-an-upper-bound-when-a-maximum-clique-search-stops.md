+++
schema_version = 1
id = "clique-013"
key = "neutral-bound"
area = "clique"
status = "open"
complexity = "standard"
priority = "low"
blocked_by = []
+++
# Report an upper bound when a maximum clique search stops

## Outcome

A stopped maximisation solve reports its proven bound, and run records and benchmark results carry it.

## Context

`Outcome` in `crates/campion-core/src/solve.rs` has only `lower_bound`, so `crates/campion-clique/src/max_clique.rs` returns `lower_bound: None` when a limit stops it, although the colour count it has already computed is a valid upper bound on the clique size. The run record in `campion-runner` is versioned JSON; follow its versioning rule if a field is added or renamed. `clique-008` makes `campion-bench` aware of maximisation; this task makes core able to carry the bound. Minimising families must read as before. `lower_bound` appears in about 43 files, including the Python and C++ bindings, and core's vocabulary is a shared API, so the user chooses the shape first: rename the field to a direction-neutral `bound`, add an `upper_bound` beside it, or keep the name and document it as the proven bound. A rename needs `just ffi-generate` and the `.pyi` stubs. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Done when

- [ ] The user's choice of shape is recorded in the task result.
- [ ] Core's outcome carries a proven bound for either direction, with documentation that says which side it bounds for a minimising and a maximising family.
- [ ] A max clique solve stopped by a node limit reports a bound at least the size of its best clique, and a test shows the bound is at least the oracle's optimum on small graphs.
- [ ] Existing run records still parse, or the schema version changes as the runner's rule requires.

## Validation

- Run `just check`.
