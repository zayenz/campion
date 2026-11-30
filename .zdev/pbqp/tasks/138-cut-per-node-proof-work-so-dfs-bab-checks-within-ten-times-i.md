+++
schema_version = 1
id = "pbqp-138"
key = "proof-per-node-work"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
slice = "proofs"
blocked_by = []
+++
# Cut per-node proof work so dfs-bab checks within ten times its solve

## Outcome

VeriPB's time on the CELAR6-SUB0 dfs-bab proof is split between pol and hinted RUP. Either a logging change cuts the per-node work, or a measured statement records that none of the tried changes does.

## Context

pbqp-109 (see 'Measured proof-check scaling (pbqp-109)' in ../background/primal-and-proofs.md) removed the solution-check cost. dfs-bab on CELAR6-SUB0 still checks in 72.9 s against a 3.29 s logged solve (22.2×). It writes about 70 hinted RUPs and 19 pols per node, and the D/C pols are written per bound removal. Candidates: one D/C pol per propagation fixpoint, smaller hint sets, and a smaller C in each pol.

## Boundaries

- Proofs stay in VeriPB format 3.0 and checkable by the pinned VeriPB 3.0.2.
- Search is unchanged.
- Keep to CELAR6-SUB0 and the existing manifest.

## Done when

- [ ] The background file records VeriPB's time on the CELAR6-SUB0 dfs-bab proof split between pol and hinted RUP by ablation, and the measured effect of each change tried.
- [ ] If a change helps, it is in the logger, all proofs of benchmarks/pbqp-proof.toml still check, and the section states check time against logged solve time before and after.

## Validation

- Run `just check`.
- Run `just veripb`.
- Run `just proof-check`.
- Run 3 interleaved rounds per variant and report the median and range; record the load before and after each run and mark readings above load 10 as measured under load.
