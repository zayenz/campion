# Integer linear algebra

[docs/architecture.md](../../docs/architecture.md) and [docs/adr/](../../docs/adr/README.md)
are authoritative for crate layers, API conventions and testing; ADR 0011
(vallmo depends on Campion) sets the embeddable-API requirements. The request
and its motivation are in
[integer-linear-elimination.md](../_notes/integer-linear-elimination.md).

## Objective

A new foundation crate, `campion-linear`, gives exact integer linear algebra
as a building block. Its first algorithm is fraction-free Gauss-Jordan
elimination of a sparse integer system `A x = b` into reduced row echelon
form, which vallmo's presolve uses to add implied rows next to a model's
linear equalities.

Observable success: vallmo can depend on `campion-linear` alone and, for a
system shaped like Advent of Code 2026 day 7 part 2 (about 750 variables and
650 equations of offsets `y - x = d` and midpoints `2z - x - y = 0`), get the
reduced rows, a fixing for every determined variable, or a report that the
system is inconsistent, in well under a second.

## Settled decisions

- **Foundation crate** (user decision, 2026-12-08). `campion-linear` sits in
  the foundation layer beside `campion-random` and `campion-geometry`: no
  model formats, runner adapter, oracle module, `algorithms.toml` entry or
  bindings. It depends on nothing above `campion-core`. It is recorded in the
  architecture's crate table. The facade does not re-export it.
- **Exact and checked.** Inputs and outputs are `i64`; elimination may work in
  `i128`. Every operation is checked, and an overflow is reported, never
  wrapped or saturated, so the caller can skip the system.
- **Embeddable.** A reusable workspace performs the elimination without
  allocating per call once warmed, beside a free function with the same
  verb, as the architecture's API conventions describe. Results are
  deterministic.
- **Rows.** Each output row has a pivot column that no other row mentions,
  as its first term with a positive coefficient; its other terms are free
  (non-pivot) columns; it is divided by the gcd of its entries. Rows are
  sparse, sorted by column. They are linear combinations of the input rows.
- **Inconsistency.** A combination `0 = c` with `c != 0` makes the system
  inconsistent over the rationals. A row whose coefficient gcd does not
  divide its right-hand side has no integer solution. Both are reported as
  distinct outcomes.
- **Explaining a rational inconsistency** (decided 2026-12-12 after the
  external review). Ordinary elimination tracks no multipliers. On request
  after `NoRationalSolution`, the workspace eliminates again with row
  combinations tracked and returns integer multipliers λ with λᵀA = 0 and
  λᵀb ≠ 0, not necessarily 1 and not necessarily minimal, which a public check
  confirms against the original rows. An overflow of the multipliers is
  reported apart from the elimination's, so the presolve answer survives.
  Bareiss, Hermite normal form and sparse pivoting wait for a measured host
  problem. Task: `linear-002`.

## Boundaries and non-goals

- One right-hand side per row; a caller with several solves several systems.
- Elimination is cubic and its rows may fill in; the caller bounds system
  size. Dense working rows inside one elimination are acceptable.
- Not complete over the integers: congruences that only a Hermite or Smith
  normal form exposes are not found. A Hermite normal form solver is a later
  candidate for this crate.
- No dependency on vallmo, and no constraint programming concepts.

## Testing

Focused coverage. Unit tests of the documented examples and edge cases (empty system, zero
rows, duplicate and contradictory rows, a row whose gcd does not divide its
right-hand side, overflow). Property tests on small seeded random systems
check that the reduced rows have the documented shape and the same integer
solutions as the input inside a small box of integer points, found by
enumeration. A reported inconsistency is checked independently: a rational
one by an exact rank comparison, or by its multipliers where they were
requested, and an integer one by the box having no solution. One test on a seeded day-7-shaped
system of about 750 variables guards the running time.

## Validation

`just check`; `zdev check --format json` after record changes;
`git diff --check`.
