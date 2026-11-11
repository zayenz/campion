+++
schema_version = 1
key = "primal"
area = "pbqp"
title = "S4: primal side"
+++
# S4: primal side

## Objective

Improve the primal integral and time to best-known solution on both tracks with anytime traces in the harness, descent and tabu on gain vectors, the D7 discrepancy limit, LNS through assumptions, beam RN and a min-fill elimination order in campion-graph (D10).

## Boundaries

- Starts when S3 is complete; S4 is complete when primal-promote is, and S5b waits for it (D14 order).
- Primal components need no proofs of their own: in proof mode their solutions are soli-logged and LNS sub-solves are not logged (primal-and-proofs.md, Recommended basic S4 plan), so LNS reports only Feasible or Unknown.
- LNS uses D7 assumptions; a separate sub-instance is built only if measurement shows assumption setup dominating.
- Random choices are seeded per task and work is counted in iterations or nodes, never time, in deterministic use (D18).
