# Integer linear elimination for vallmo presolve

Requested by vallmo (2026-12-08) for its presolve `equations` slice. vallmo
depends on Campion, never the reverse; this is the building block vallmo needs,
not a solver to copy there.

## Need

Fraction-free Gauss-Jordan elimination of a sparse integer system `A x = b`,
with one or more right-hand sides, into reduced row echelon form:

- every row has a pivot variable that no other row mentions, as its first
  term with a positive coefficient, and otherwise mentions only free
  (non-pivot) variables;
- each row is divided by the gcd of its entries;
- a row reduced to `0 = c` with `c != 0` reports the system inconsistent over
  the rationals; a row that a gcd cannot divide is inconsistent over the
  integers;
- every step is checked: an overflow is reported, never wrapped, so the caller
  can skip the component (vallmo keeps i64 coefficients within a backend's
  value range, and elimination may use i128 internally);
- the rows are linear combinations of the input rows, so they hold in every
  solution. A row with a single variable fixes that variable.

## Shape of the use

vallmo builds one system per connected component of its unenforced linear
equalities, under a size cap, and adds the reduced rows as redundant
constraints next to the originals (as Feydy and Stuckey keep theirs). No new
variables are introduced. Sparse input and output (rows as sorted
`(column, coefficient)` lists) suit it; dense rows are acceptable inside one
component.

## Motivation and reference

Advent of Code 2026 day 7 part 2 (offset chains `Y = X + d` and midpoints
`2Z = X + Y` over about 750 locations) times out at 30 s under bounds
propagation on both vallmo backends. Posting the reduced rows solves it in
about 0.09 s with no failures. The AoC solution's `System::reduce`
(`~/projects/aoc/advent-of-code-2026/days/day07/src/main.rs`) is the working
prototype: fraction-free Gauss-Jordan over i128, gcd-normalised rows, a
positive pivot.

## Later

A Hermite normal form solver would decide integer feasibility exactly and
parametrise all integer solutions; elimination over the rationals misses some
congruences. It remains a later candidate.
