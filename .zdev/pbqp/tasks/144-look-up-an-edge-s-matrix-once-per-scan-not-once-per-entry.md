+++
schema_version = 1
id = "pbqp-144"
key = "edge-lookups-once"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "high"
slice = "perf"
blocked_by = []
+++
# Look up an edge's matrix once per scan, not once per entry

## Outcome

The kernels that read many entries of one edge resolve its matrix and moved costs once, so a solve spends far less time finding matrices, and every solve does exactly what it did before.

## Context

pbqp-096 measured the share of samples spent finding an edge's matrix and metadata from its id ([matrix-storage.md](../background/matrix-storage.md) §3): 43-48% on the generated layout instance, 51-53% on sqlite3VdbeExec, 28-31% on BZ2_compressBlock, 15-22% on sqlite3GenerateConstraintChecks. `WorkingGraph::reparametrised_cost` (`crates/campion-pbqp/src/working.rs`) calls `reparametrised`, and so the edge, instance and metadata lookups, for every entry; its share is 36% on layout and 26% on VdbeExec. The callers that loop over entries are `degree_two_matrix`, `merged_matrix`, the functional test and `determined_options` in `src/reduction.rs`, `early_scores` in `src/heuristic.rs`, bucket elimination in `src/working/elimination.rs`, and `src/propagation.rs` and `src/propagation/virtual_arc_consistency.rs`. The LLVM selection rule's `denied_options`, `unsafe_options` and `is_functional` look up metadata once per edge and take another 17% on VdbeExec; it tests every remaining node again before each RN step (pbqp-094, [reuse-across-edits.md](../background/reuse-across-edits.md) §3). `reparametrised::<O>` already gives a view with the orientation in its type (pbqp-118). The probe patch, the sampling harness and the raw samples are in `~/projects/campion-evidence/campion/pbqp-096/`.

## Boundaries

- Behaviour is unchanged: every named configuration keeps its status, cost, lower bound, assignment, node count and proof bytes.
- No new matrix storage form or stored transpose (pbqp-096, brief D4), and no cache that must be trailed (D16).
- Change the metadata lookups of the LLVM rule only where a measurement shows a gain; a smarter selection rule or incremental candidate lists are a separate task.

## Done when

- [ ] No loop over the entries of one edge looks the edge up again per entry, in the callers named above and in any other found by searching the crate.
- [ ] Node counts, costs, bounds and assignments are the same before and after on the compiler sample of pbqp-096, the generated layout instance, 1aho or another real instance with d above 40, and a gap instance, for the default solver, `pbqp.rn_llvm` and a configuration with RII; proofs of a small instance with and without RII are byte-identical.
- [ ] The task result gives CPU time before and after on those instances, interleaved, as medians and ranges with the load, and the new lookup share on layout and VdbeExec.

## Validation

- Run `just check`.
- Keep each measuring script to about a minute; no whole-track benchmark run is needed.
