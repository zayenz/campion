+++
schema_version = 1
id = "pbqp-060"
key = "hbfs-proof"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "high"
slice = "parallel"
blocked_by = ["pbqp-059"]
+++
# Log proofs for sequential HBFS

## Outcome

Proof mode accepts sequential HBFS, and VeriPB accepts the proofs of `pbqp.hbfs_wdeg_edac` on the benchmark subset, meeting the S3 exit criterion for sequential HBFS proofs.

## Context

The S3 row of D14 in `brief.md` requires sequential HBFS proofs to check. [primal-and-proofs.md](../background/primal-and-proofs.md) Q2 (HBFS, CABS and parallel search) says every derived constraint is a nogood over decision literals, so HBFS logs clauses as nodes close, and a suspended node's parent clause follows once its children close. The global lower bound at a stop is the least open bound, which a bounds conclusion must justify from the open nodes' paths. The DFS proof logging of proof-search is the base. Read the [parallel slice](../slices/parallel.md).

## Boundaries

- Sequential HBFS only; parallel configurations stay refused.

## Done when

- [ ] Proof mode accepts HBFS; a finished solve concludes optimality or infeasibility and a stopped one concludes the reported bounds.
- [ ] Tier-1 tests write HBFS proofs on brute-forceable generated instances, and a tier-2 check runs VeriPB with every proof accepted.
- [ ] VeriPB accepts the proofs of `pbqp.hbfs_wdeg_edac` on every instance of the proof manifest that finishes within its limit, and the task result reports overhead against DFS proofs.

## Validation

- Run `just check`.
- Run the proof-check recipe on the proof manifest from a clean checkout, on the M1 Max with one run at a time.
