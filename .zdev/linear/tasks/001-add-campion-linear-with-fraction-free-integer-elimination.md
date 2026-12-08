+++
schema_version = 1
id = "linear-001"
key = "elimination"
area = "linear"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = []
+++
# Add campion-linear with fraction-free integer elimination

## Outcome

A new foundation crate `campion-linear` eliminates a sparse integer system `A x = b` into reduced row echelon form by fraction-free Gauss-Jordan elimination, through a free function and a reusable workspace. It returns the reduced rows, or reports a rational inconsistency, an integer inconsistency, or an overflow.

## Context

Requested by vallmo's presolve `equations` slice; the area brief `.zdev/linear/brief.md` holds the settled decisions (foundation crate, checked i64/i128 arithmetic, embeddable workspace, row shape, distinct inconsistency outcomes) and the testing level, and `.zdev/_notes/integer-linear-elimination.md` the motivation. The working prototype is `System::reduce` in `~/projects/aoc/advent-of-code-2026/days/day07/src/main.rs`: dense i128 rows, one pivot per column in order, each other row combined by `row * (p/g) - pivot * (r/g)` with `g = gcd`, then gcd-normalised with a positive leading entry. It handles two right-hand sides; this crate takes one. Its puzzle input stays in the AoC repository. Follow the architecture's layering, crate table and API conventions (free function plus `XWorkspace` with the same verb, an outcome enum for a polynomial algorithm, `Options` only if settings are needed) and look at `crates/campion-random` and `crates/campion-geometry` for foundation-crate shape. Decide in the plan whether the rational-inconsistency outcome carries the input-row multipliers as a checkable certificate (Campion's convention for polynomial algorithms) or only the offending combination, weighing the cost of tracking multipliers; record the choice in the crate docs.

## Boundaries

- Foundation crate only: no formats, runner adapter, oracle module, `algorithms.toml` entry, facade re-export or bindings.
- No Hermite or Smith normal form; one right-hand side per row.
- No vallmo dependency and no constraint programming concepts; nothing in other crates changes except the workspace member list, `Cargo.lock` and the architecture's crate table.

## Done when

- [x] `crates/campion-linear` is a workspace member, documented in `docs/architecture.md`'s crate table as a foundation crate, with crate docs and a doctest showing elimination of a small system.
- [x] The reduced rows have the brief's shape (unique pivots first with positive coefficients, free columns otherwise, gcd-normalised, sorted sparse), and the workspace gives the same results as the free function when reused across systems of different sizes.
- [x] Unit and seeded property tests cover the brief's Testing section: integer solution sets inside a small box match the input's, reported inconsistencies are confirmed independently, and overflow is reported rather than wrapped.
- [x] A seeded day-7-shaped system of about 750 variables and 650 equations reduces in well under a second in a release-mode or ordinary test run, and the measured time is recorded in the task result.

## Validation

- `just check`
- `zdev check --format json`
- `git diff --check`

## Result

New foundation crate campion-linear: a sparse reusable System and fraction-free Gauss-Jordan elimination in checked i128 (free eliminate and EliminationWorkspace), returning reduced rows in canonical primitive RREF, NoRationalSolution, NoIntegerSolution or Overflow; no allocation once warmed. Day-7-shaped 660x750 system: 70 ms debug, 6 ms release on Apple M1 Max.

Validation:

- cargo test -p campion-linear
- just rust
- just python
- just cpp (fresh cmake_build; plain target/cmake caches a removed macOS SDK)
- zdev check --format json
- git diff --check
