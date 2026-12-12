+++
schema_version = 1
id = "stable-matching-012"
key = "culture-benchmarks"
area = "stable-matching"
status = "open"
complexity = "standard"
afk = true
priority = "low"
blocked_by = []
+++
# Benchmark the rotation solvers on several preference cultures

## Outcome

Manifests over generated instances from several preference cultures, and a documentation section, report for optimal stable marriage and for stable roommates the rotation count, precedence arcs, solving time and certificate replay time separately, and say whether roommates rotation processing is worth optimising.

## Context

The existing manifests (`benchmarks/stable-matching-*.toml`) use the crate's uniform generators. Boehmer, Heeger and Szufa's map of 460 synthetic stable roommates instances over ten statistical cultures (JAIR 79, 2024; cpkb `2024-boehmer-a-map-of-diverse-synthetic-stable-matching-insta`) shows that results vary strongly by culture. Generate instances of the same nature (for example impartial culture, Mallows, Euclidean, attributes and fame-style cultures) with seeded generators rather than committing outside files. For weighted marriage, use Siala's rotation-based formulation and its perturbed Irving–Leather instances (cpkb `2017-siala-rotation-based-formulation-for-stable-matching`; https://doi.org/10.1007/978-3-319-66158-2_17), as the brief's sources name.

Measure separately: the number of rotations and precedence arcs, the solve, and the independent replay in `check_optimal` (`crates/campion-stable-matching/src/optimal/check.rs`, around line 48), which must stay. Complete-list comparisons with matchingR cannot validate incomplete-list non-existence; keep Tan's stable-partition checks for that. If roommates rotation processing turns out material, the candidate change is in `forms_odd_party` and `set_aside` (`crates/campion-stable-matching/src/roommates.rs`, around lines 140–160): dense marked membership instead of two sorted copies, and touched flags instead of an ordered set, preserving canonical party order. That change is a follow-up task, not this one.

## Boundaries

- Measurement only; no solver change.
- No SMTI or hospitals/residents-with-couples solver.
- Outside instance files stay out of git.

## Done when

- [ ] Seeded generators produce marriage and roommates instances for at least three cultures, and manifests pin them.
- [ ] A documentation section reports rotation count, precedence arcs, solve time and replay time per culture from release runs, with the commit and commands.
- [ ] It states whether roommates rotation processing is a material share of the time, and so whether the optimisation above is worth a task.

## Validation

- `just rust`
- A release run of the new manifests with `just bench`.
