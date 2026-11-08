+++
schema_version = 1
id = "pbqp-013"
key = "matrix-metadata"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "high"
slice = "core"
blocked_by = []
+++
# Compute metadata for every interned matrix

## Outcome

Every matrix the solver uses carries crate-private metadata computed once when it is created: row and column ∞ bitmasks, zero, constant, has-∞, row- and column-functional, and LLVM's worst-row/column and unsafe-row/column summaries.

## Context

D4 in `.zdev/pbqp/brief.md` lists the metadata. Hard propagation (D16) reads the ∞ bitmasks; RE needs zero and constant; RM needs the functional flags (a matrix is row-functional when each row has at most one finite entry, and column-functional likewise); the faithful LLVM selection rule in the rn-heuristic task needs LLVM's NodeMetadata summaries described in [the reference implementations](../background/reference-implementations.md): per orientation, the worst row's count of ∞ entries and the set of unsafe columns (columns with an ∞ in some row), both ignoring the spill row and column 0. Matrices are interned in `crates/campion-pbqp/src/intern.rs` and stored in `Instance` (`src/model.rs`) as original and normalised tables; compute metadata for both, from a `Matrix` with one function that later tasks also call for merged and created matrices. Domains can exceed 64 options (ProteinDesign has hundreds), so the masks need a small fixed-width bitset over words; the working-graph task reuses it for domains.

## Boundaries

- Keep the metadata `pub(crate)`; do not change the public builder API or the instance's tables.

## Done when

- [x] Each original and normalised matrix of a built instance has its metadata.
- [x] Unit tests check each property on hand-built matrices, including a non-square matrix, a matrix with more than 64 columns, an all-∞ row, a row-functional matrix that is not column-functional, and a matrix whose only ∞ entries lie in row or column 0 (which must not count towards the worst-row or unsafe summaries).

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Added crate-private MatrixMetadata, computed once per interned original and normalised matrix: per-row and per-column ∞ bitsets over a new word-based Bitset (handles more than 64 options), zero, constant (finite and uniform), has-∞, row- and column-functional, and LLVM's worst-row/column counts and unsafe rows/columns ignoring spill row and column 0. Empty matrices, which the builder accepts, have defined metadata. D4's independent and structural-kind flags are covered by constant and the functional flags.

Validation:

- just check passed
- just msrv passed
- independent verification (Codex gpt-6.1-sol): full review found an empty-matrix panic; corrected; focused recheck passed on snapshot W3ebf535265dc5fff
