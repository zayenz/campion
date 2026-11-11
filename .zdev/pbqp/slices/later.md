+++
schema_version = 1
key = "later"
area = "pbqp"
title = "S7: later items"
+++
# S7: later items

## Objective

Separate items after S5b: DFS work stealing, merging parallel proofs, reading OpenGM HDF5 input, and investigations for incremental reuse, root LP bounds and structured matrices.

## Boundaries

- Every item waits for S5b to finish (s5b-promote); none blocks another.
- An item whose exit criterion is not yet defined starts as an investigation.
- OpenGM input makes libhdf5 a system build dependency (user decision, 2026-11-10).
