+++
schema_version = 1
id = "pbqp-099"
key = "qpbo-root"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
slice = "search"
blocked_by = ["pbqp-097"]
+++
# Add a QPBO root step for two-option nodes

Closed without implementation on the no-go from pbqp-097. The done conditions are ticked only so that the task can close; none was built. See Result.

## Outcome

At the root, on each connected component whose live nodes all have two options, a QPBO step computes the roof dual by maximum flow on the doubled graph with campion-graph's Dinic, leaves a Δ-certificate in a ×2 scale and fixes persistent nodes, as benchmark configuration `pbqp.dfs_bab_wdeg_edac_qpbo`, and proof mode logs each fix as a `red` step with a constant witness.

## Context

The brief's Adjacent algorithms section (QPBO) says that on two-option PBQP the roof dual equals the local-polytope LP, so QPBO adds only speed and persistent fixes, only where d = 2 (for example PIC2011 Grid), and that Dinic on the doubled graph is enough; this answers open decision 7 of [flows-and-cuts.md](../../graph/background/flows-and-cuts.md). Build it only if `persistency-measure` recorded a go in `brief.md`; on no-go the coordinator closes this task. The roof dual is half-integral, hence the ×2 scale; D16 keeps i64 exactness by scaling, and if vac-root (pbqp-081) has landed, reuse its scaling contract with K = 2 rather than defining a second one. Dinic is `campion_graph::flow` with its `FlowWorkspace`. A persistent fix says only that some optimum agrees with it, so RUP cannot derive it; the proof uses `red` with a witness that sets the fixed literals (roadmap note section 8, Q3), building on the `red` steps of proof-rii (pbqp-055). In the local-polytope encoding (D19) that witness must also remap the pair literals y of every edge at a fixed node, and the `red` subproof must show the objective does not increase, so start with a hand-built VeriPB experiment on a small fixture that covers both before writing the logging. s5b-study (pbqp-089) evaluates this configuration; the coordinator adds it as a blocker there after import, and closes this task on a no-go. Read the [search slice](../slices/search.md).

## Boundaries

- Root only, and only on components whose live nodes all have two options; elsewhere the step does nothing.
- Cost moves stay EPTs on the shared Δ state (D16).

## Done when

- [x] `pbqp.dfs_bab_wdeg_edac_qpbo` runs the step, and its documentation states where it applies, the doubled-graph construction, the scale and the persistency rule.
- [x] A property test on brute-forceable two-option instances shows the bound is at least the EDAC bound from the same state and at most the optimum, the certificate checks, and the optimum with every fix applied equals the optimum without them.
- [x] The task result reports the VeriPB experiment on the `red` witness, covering the remapped pair literals and the objective non-increase, with its files and VeriPB's output.
- [x] Exactly one of: (a) proof mode logs each fix with a constant-witness `red` step, and VeriPB accepts the proofs on brute-forceable fixtures and on the proof manifest's two-option instances; or (b) proof mode refuses the configuration with a typed error, a test shows the refusal, and the task result records the derivation that failed.
- [x] The exact-search oracle checks cover the configuration, and manifests run it on the two-option instances that `persistency-measure` found, with proven optima agreeing with toulbar2 and the task result comparing fixed nodes, nodes and time with the default.

## Validation

- Run `just check` and `just veripb`.
- Run `just bench`, `just crosscheck-toulbar2` and the proof-check recipe on the new manifests from a clean checkout, on the M1 Max with one run at a time.

## Result

Closed without implementation on the no-go that pbqp-097 recorded in brief.md (Adjacent algorithms, Measured): only PIC2011 Grid is binary after Campion's root, and neither part_opt (which subsumes QPBO's persistency) nor DEE fixes any of its 3,600 two-option nodes; on ChineseChars part_opt only matches DEE. Nothing was built, and the implementation blockers pbqp-053 and pbqp-078 were dropped. Per pbqp-089, a task closed on a no-go from its gate counts as evaluated.

Validation:

- Gate decision from pbqp-097's verified measurement (.zdev/pbqp/background/persistency-measure.md, commit 7c7d9ee).
