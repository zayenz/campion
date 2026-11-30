+++
schema_version = 1
id = "pbqp-109"
key = "proof-check-scaling"
area = "pbqp"
status = "done"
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

- [x] The background file has a section with VeriPB's time by step kind on the CELAR6-SUB0 proof, measured by ablation where VeriPB reports no per-kind time, and the measured effect of each change tried.
- [x] If a change helps, it is in the logger, all proofs of `benchmarks/pbqp-proof.toml` still check, and the section states check time against solve time before and after.
- [x] The section states whether a check time within ten times the logged solve time is reachable and what would be needed.

## Validation

- Run `just check`.
- Run `just proof-check`.

## Result

Cause: VeriPB 3.0.2 accepts a logged solution without propagation only when the listed literals satisfy every constraint; x-only soli always missed that and were propagated through every live derived constraint, 80–94% of the CELAR6-SUB0 DFS and HBFS check time. Adopted: soli list every variable the proof knows (x, model and introduced y, RII z and t), and the last hint-free search RUPs (leaf, bound-pruning close) carry hints. Check against logged wall solve: DFS 71.3 → 2.40 s (4.8×), HBFS 105.3 → 7.16 s (8.8×), dfs-bab 116.9 → 72.9 s (22.2×); stopped CELAR RII proofs now check (161–189 s). Not within 10× of solver elapsed time (10.6×, 14.0×, 24.4×). Deleting stale C before soli gave nothing; dropping deletions timed out. Each soli grows to 1.02 MB on CELAR6-SUB0; LNS and fusion log few improvements (median 1, max 42 over 73 runs), so they keep the full form. Recorded in primal-and-proofs.md, 'Measured proof-check scaling (pbqp-109)'.

Validation:

- Independent verifier PASS (codex gpt-6.1-sol): proof_logging tests debug and release, proof tests, clippy --all-features -D warnings, fmt, git diff --check, zdev check, and a regenerated CELAR6-SUB0 DFS proof accepted by VeriPB 3.0.2 in 2.41 s
- just check, just veripb and just proof-check (143 accepted, 0 timeouts) passed at the implementation
