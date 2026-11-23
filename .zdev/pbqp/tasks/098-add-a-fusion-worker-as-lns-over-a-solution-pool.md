+++
schema_version = 1
id = "pbqp-098"
key = "fusion-worker"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
slice = "primal"
blocked_by = ["pbqp-074", "pbqp-072", "pbqp-075"]
+++
# Add a fusion worker as LNS over a solution pool

## Outcome

Benchmark configuration `pbqp.fusion` repeatedly fuses two solutions from a pool by restricting each node to their two options with D7 assumptions and running the exact solve under a node cap, and the task result measures its primal integral on both tracks, including how badly register-renamed colourings fuse.

## Context

The brief's Adjacent algorithms section (Fusion moves, Lempitsky et al. 2010) settles that fusion needs no QPBO here: restrict node i to {aᵢ, bᵢ} through D7 assumptions and run exact search with a node cap, which is fusion done as LNS. Reuse the LNS task's repair solve, warm start and solution-only result contract (pbqp-074, `pbqp.lns`) and the primal-metrics task's anytime traces. The pool takes solutions from RN, descent, tabu, beam RN and the incumbent (roadmap note section 8, Q2). Two colourings that differ by a register renaming agree on few nodes and fuse to little, so measure that risk on the compiler track, whose flat costs and interchangeable registers [toulbar2-gap.md](../background/toulbar2-gap.md) §5 describes; symmetry handling itself is pbqp-085. This task should land before pbqp-076, so that primal-workers can offer fusion as a worker kind; the coordinator adds that ordering. Read the [primal slice](../slices/primal.md).

## Boundaries

- Status is `Feasible` or `Unknown` only, as for LNS. Fusion sub-solves are never proof-logged; in proof mode each solution is logged with `soli`.
- Seeded, with work counted in nodes, so runs are deterministic under a node budget (D18).
- Aligning register labels before fusing is out of scope; if the renaming risk is material, the task result proposes it as a follow-up.

## Done when

- [x] `pbqp.fusion` runs with a documented pool (sources, size and replacement rule), pair selection and node cap, and every reported solution passes the checker.
- [x] Repeated seeded runs under a node budget give identical results, and a focused test shows that a fusion never returns a solution worse than the better of its two inputs.
- [x] Manifests run it on the gap, mid-sized and compiler manifests, and the task result reports primal integral and time to best-known against `pbqp.lns` and the tabu configuration.
- [x] On the compiler track, the task result reports the share of fusions that improve on both inputs, split by how many nodes the inputs agree on, with a stated test for inputs that differ by a register renaming.

## Validation

- Run `just check`.
- Run `just bench` on the new manifests from a clean checkout, on the M1 Max with one run at a time.

## Result

pbqp.fusion runs as LNS over a pool of 8 solutions with documented sources, replacement, pair draws and a 1,000-node cap. Against pbqp.lns its primal integral is close: lower on gap and mid, higher on compiler. On the compiler track only 1.6% of 4,967 fusions improved on both inputs. Every fusion exhausted its restricted instance in 1.2 nodes on average. Per instance, 83-100% of disagreeing nodes were two registers of the same pbqp-085 class, and 10.6% of input pairs were exact register renamings, so the renaming risk is material.

Validation:

- just check passed
- just bench ran the gap, mid and compiler fusion, LNS and tabu manifests one at a time from the clean snapshot pbqp-098-measure; results are in .zdev/pbqp/background/primal-and-proofs.md
