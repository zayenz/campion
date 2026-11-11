+++
schema_version = 1
key = "parallel"
area = "pbqp"
title = "S3: HBFS and parallelism"
+++
# S3: HBFS and parallelism

## Objective

Sequential HBFS on the open-node record and path-prefix store, a DFS restart policy for ordering robustness, a portfolio sharing the incumbent, parallel HBFS with the open list as the work pool, and a deterministic mode by bulk-synchronous HBFS rounds (D12), measured as speedup curves on both tracks.

## Boundaries

- Starts when S6 is complete; S3 is complete when parallel-promote is, and S4 waits for it (D14 order).
- Optimality and infeasibility come from coverage, never a worker's label; offer before you prune (D12).
- A global lower bound covers every region not yet closed, including leased ones.
- Proof mode stays sequential; parallel configurations are refused in proof mode until S7.
- The path store, open list, task pool and statistics stay free of PBQP types (D17, Location).
- DFS work stealing by path replay is S7.
