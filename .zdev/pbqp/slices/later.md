+++
schema_version = 1
key = "later"
area = "pbqp"
title = "S7: later items"
+++
# S7: later items

## Objective

Separate items after S5b: DFS work stealing, merging parallel proofs, reading OpenGM HDF5 input, and investigations for incremental reuse, root bounds and structured matrices. The hard-track diagnosis (pbqp-095) comes first: it classifies the misses of `benchmarks/pbqp-hard.toml` against matched toulbar2 runs and tries a root-only TRW-S bound only if root gaps dominate.

## Boundaries

- pbqp-095 runs without waiting for S5b. DFS work stealing, merging parallel proofs, incremental reuse and structured matrices are parked behind it, and each also waits for S5b to finish (s5b-promote) (brief D14, decided 2026-12-12 after the external review).
- An item whose exit criterion is not yet defined starts as an investigation.
- OpenGM input makes libhdf5 a system build dependency (user decision, 2026-11-10). Closing that item is proposed and waits for the user (revisit-parked gate).
