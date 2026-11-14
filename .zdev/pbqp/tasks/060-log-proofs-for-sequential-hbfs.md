+++
schema_version = 1
id = "pbqp-060"
key = "hbfs-proof"
area = "pbqp"
status = "done"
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

- [x] Proof mode accepts HBFS; a finished solve concludes optimality or infeasibility and a stopped one concludes the reported bounds.
- [x] Tier-1 tests write HBFS proofs on brute-forceable generated instances, and a tier-2 check runs VeriPB with every proof accepted.
- [x] VeriPB accepts the proofs of `pbqp.hbfs_wdeg_edac` on every instance of the proof manifest that finishes within its limit, and the task result reports overhead against DFS proofs.

## Validation

- Run `just check`.
- Run the proof-check recipe on the proof manifest from a clean checkout, on the M1 Max with one run at a time.

## Result

Proof mode accepts sequential HBFS. The proof log keeps a parked tree that mirrors the HBFS open list. A parked node keeps its clauses and its moves as sparse terms, and its D is deleted from the proof. A parked node closes by RUP once its children close. A restored node is logged as a new node below the root and re-derived by its replay. HBFS prunes are justified while the frame's D is alive, and a floor prune is justified through parked ancestors. At finish a closing walk covers discarded nodes. A stopped solve proves exactly its reported lower bound through a guard literal introduced by two red steps. The search gains a Park event, a node on Open and a bound on Branch. ProofError::Unsupported is removed, and the CLI gains hbfs-wdeg-edac. DFS proofs are byte-identical: all 704 files match the 93ffdf0 baseline. just proof-check accepted 64 proofs, rejected none and had one known timeout (CELAR6-SUB0 dfs-bab-wdeg-edac-rii). Every hbfs-wdeg-edac proof was accepted, CELAR6-SUB0's in 584 s against DFS's 100 s, under load up to 617, so both times are inflated. Proofs take 3.9 KB per node under HBFS against 3.8 KB under DFS on example.wcsp, and 22.9 against 18.1 KB on CELAR6-SUB0. Recorded in primal-and-proofs.md.

Validation:

- cargo fmt check, just check (2178 Rust, 515 Python and 6 C++ tests) and just veripb (all proofs accepted, including the new ancestor-floor test) passed. just proof-check on benchmarks/pbqp-proof.toml was run alone on the M1 Max on the working tree: 64 accepted, 0 rejected, 1 known timeout. Load from other sessions rose from 15 to 617 during the run. The DFS byte-identity check compared 704 files. git diff --check passed. The independent Codex verifier failed the first round on a deleted-constraint bug in refute_through_ancestors, reproduced by hand, and on reversed guard docs. Both were fixed, with a regression test under the tier-1 checker and VeriPB, and the re-check passed.
