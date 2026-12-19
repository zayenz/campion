+++
schema_version = 1
id = "stable-matching-012"
key = "culture-benchmarks"
area = "stable-matching"
status = "done"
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

- [x] Seeded generators produce marriage and roommates instances for at least three cultures, and manifests pin them.
- [x] A documentation section reports rotation count, precedence arcs, solve time and replay time per culture from release runs, with the commit and commands.
- [x] It states whether roommates rotation processing is a material share of the time, and so whether the optimisation above is worth a task.

## Validation

- `just rust`
- A release run of the new manifests with `just bench`.

## Result

Added seeded preference-culture generators (Mallows with normalised dispersion, 2-D Euclidean, attributes, Irving-Leather with Siala's perturbation) and two manifests (8 marriage, 5 roommates instances), plus ignored release-mode timing harnesses. The optimal and roommates pages record rotations, arcs and step times per culture. Roommates rotation processing is about 0.1% of a solve and phase one 90% or more, so the forms_odd_party/set_aside change is not worth a task.

Validation:

- Independent verifier PASS (after a docs fix): cargo test -p campion-stable-matching, cargo test -p campion-bench stable_matching (5), clippy -D warnings, fmt, git diff --check; figures recomputed from the evidence in campion-evidence/campion/stable-matching-012; implementer just bench on both manifests clean; just rust passed apart from one unrelated campion-bench subset_dp test that timed out under load and passes alone.
