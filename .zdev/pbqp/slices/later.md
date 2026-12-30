+++
schema_version = 1
key = "later"
area = "pbqp"
title = "S7: later items"
+++
# S7: later items

## Objective

Separate items after S5b: DFS work stealing, merging parallel proofs, reading OpenGM HDF5 input, and investigations for reuse across edits, root bounds and structured matrices. The hard-track diagnosis (pbqp-095) comes first: it classifies the misses of `benchmarks/pbqp-hard.toml` against matched toulbar2 runs and tries a root-only TRW-S bound only if root gaps dominate.

## Boundaries

- pbqp-095 runs without waiting for S5b. DFS work stealing is parked behind it, and also waits for S5b to finish (s5b-promote) (brief D14, decided 2026-12-12 after the external review).
- Merging parallel proofs is answered by a prototype outside the tree (pbqp-092, brief D19).
- Reuse across edits is answered (pbqp-094): it is not built, because no caller has asked for it and a warm start already saves most of a re-solve wherever the old optimum stays feasible (brief D7, which gives the condition to reopen it).
- Structured matrices are answered (pbqp-096): matrices stay dense, because no other form measured would save much memory, and a transpose would save an estimated 5% of the time at most (brief D4; [matrix-storage.md](../background/matrix-storage.md) §5 gives the conditions to reopen it).
- An item whose exit criterion is not yet defined starts as an investigation.
- OpenGM input is read by a small HDF5 reader in campion-pbqp, without libhdf5 (brief D8).
