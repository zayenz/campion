+++
schema_version = 1
id = "path-search-029"
key = "difference-path-check"
area = "path-search"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Check a bounded difference-constraint path a host receives

## Outcome

`DifferenceConstraints` has a check that confirms, without searching, that a path of constraint ids returned by `bounded_path` and held by a host is a walk from the source to the target using only constraints older than the given mark, with a total weight within the bound.

## Context

path-search-024 added `DifferenceConstraints::bounded_path` (`crates/campion-path-search/src/difference_constraints.rs`, about lines 330–360), which vallmo's difference logic uses to explain a propagated atom lazily. The explanation crosses into the host's trail, so the host benefits from a cheap check of the ids it keeps. The differential test in `crates/campion-path-search/tests/difference_constraints.rs` (`check_query`, about lines 212–240, driven by the random add/rollback property test) already walks the returned path by hand; the external review of 2026-12-12 (section 4C) asked to make that walk a public check. Check: every id is below `mark.constraint_count()`; the first constraint leaves the source, each next one leaves where the previous ended, and the last ends at the target; an empty path only when source equals target and the bound is not negative; the weight sum, computed in `i128`, is at most the bound. A rolled-back mark is handled as `bounded_path` handles it. Follow the "Checks" rule in `docs/conventions.md` (a method on the model) and its typed violation style.

## Boundaries

- No general deletion, UTVPI constraints, or reserve operation for more nodes or a larger weight limit.
- Keep project scheduling's batch `stn` separate; do not route it through `DifferenceConstraints`.
- Keep the existing public API and behaviour; additions only.

## Done when

- [x] A documented check method on `DifferenceConstraints` returns a typed violation for an id at or after the mark, a broken walk, a wrong start or end, and a sum above the bound.
- [x] The random add/rollback property test passes every returned path through the new check instead of its hand-written walk.
- [x] Focused tests show each violation on a tampered path, including a sum that would overflow `i64`.
- [x] The `DifferenceConstraints` row in `docs/conventions.md` names the check.

## Validation

- Run `cargo test -p campion-path-search --locked`.
- Run `just check`.

## Result

DifferenceConstraints::check_bounded_path confirms without searching that a host's path is a walk from source to target over constraints older than the mark whose i128 weight is within the bound, reporting a typed PathViolation (AfterMark, WrongStart, BrokenWalk, WrongEnd, AboveBound); panics like bounded_path on a rolled-back mark or unknown node. The add/rollback property test validates returned paths through it; tamper and i64-overflow tests cover each violation; docs/conventions.md names bounded_path and check_bounded_path as the witness.

Validation:

- just check in the worktree; verifier just rust on the rebased branch; independent verifier pass; landed changed lines identical to the verified commit (only diff context in docs/conventions.md differs)
