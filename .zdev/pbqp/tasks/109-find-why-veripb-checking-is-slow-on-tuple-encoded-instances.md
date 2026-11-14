+++
schema_version = 1
id = "pbqp-109"
key = "proof-check-scaling"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
slice = "proofs"
blocked_by = []
+++
# Find why VeriPB checking is slow on tuple-encoded instances

## Outcome

The cause of VeriPB's checking time on CELAR6-SUB0 is recorded, with either a logging change that cuts it or a measured statement that none of the tried changes does.

## Context

[primal-and-proofs.md](../background/primal-and-proofs.md) records that CELAR6-SUB0, with 16 nodes, 116 search nodes and a 2.1 MB proof, takes VeriPB 65 to 111 s; the HBFS proof takes 584 s of a 600 s limit and the RII proof times out. Proofs run 18 to 23 KB per search node. At that rate an instance of 171,000 search nodes is uncheckable, and `benchmarks/pbqp-proof.toml` otherwise holds instances of one to three nodes, so "all proofs check" says little about scale. Candidate causes to test: `rup` steps propagating over the full tuple encoding where a `pol` step with hints would do, constraints never deleted after their subtree closes, and the size of the OPB model itself. `pbqp-080` and `pbqp-083` will add more `red` steps, so this comes first in practice. Read the [proofs slice](../slices/proofs.md). Proof checking runs through the explicit recipes `just veripb` and `just proof-check`, never in routine checks. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Boundaries

- Proofs stay in VeriPB format 3.0 and checkable by the pinned VeriPB.

## Done when

- [ ] The background file has a section with VeriPB's time by step kind on the CELAR6-SUB0 proof, measured by ablation where VeriPB reports no per-kind time, and the measured effect of each change tried.
- [ ] If a change helps, it is in the logger, all proofs of `benchmarks/pbqp-proof.toml` still check, and the section states check time against solve time before and after.
- [ ] The section states whether a check time within ten times the logged solve time is reachable and what would be needed.

## Validation

- Run `just check`.
- Run `just proof-check`.
