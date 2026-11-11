+++
schema_version = 1
key = "perf"
area = "pbqp"
title = "Per-node speed-ups before S6"
+++
# Per-node speed-ups before S6

## Objective

Cut the per-node cost that the pbqp-045 profile found, full-support recomputation in DAC and EAC and hard propagation, without changing what the search does, so S6 and S3 build on a faster engine.

## Boundaries

- Search behaviour is unchanged: every named configuration keeps its status, cost, lower bound and node count.
- Residues and other caches are untrailed hints, validated before use (D16).
- Measurements follow pbqp-045: the M1 Max, one run at a time, at a stated commit, results kept untracked under target/.
