+++
schema_version = 1
id = "scheduling-052"
key = "rcpsp-sampling"
area = "scheduling"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["scheduling-051", "structure-027"]
+++
# Compare the RCPSP heuristics on common sets and add seeded sampling

## Outcome

Multipass and forward-backward improvement are measured on the same j30, j60 and j120 sets, and a seeded sampling search over activity lists, `project.sampling`, improves on the deterministic schedule within a documented budget of complete decoded schedules, with its deviation and time reported for budgets of 1, 10 and 100 schedules.

## Context

The current figures cannot be compared: `docs/algorithms/project-multipass.md:198-199` reports 302 of 480 j30 optima reached with 2.15% mean deviation, and `docs/algorithms/project-forward-backward.md:199-202` reports j60 and j120 only, with 97 of 510 j120 best-known values reached and 7.07% mean deviation on that subset. First add the missing manifests so that both solvers run on j30, j60 and j120 (`benchmarks/project-multipass-j30.toml` and `benchmarks/project-forward-backward-j60.toml`/`-j120.toml` show the layout; PSPLIB stays fetch-only), and put one table of both on each page.

Then add the sampling search following Kolisch, "Serial and parallel resource-constrained project scheduling methods revisited", EJOR 90 (1996): keep the deterministic multipass or forward-backward schedule as the first incumbent, then repeatedly build a precedence-feasible activity list by choosing among the eligible activities at random, biased by a priority rule, decode it with `serial_sgs::Workspace::decode` (`crates/campion-project-scheduling/src/serial_sgs.rs:183`) and improve promising schedules with `forward_backward::improve` (`crates/campion-project-scheduling/src/forward_backward.rs:91`). Count every complete decoded schedule against the budget, including the decodes inside the improvement, and report that count as the node count, following the unit rule that `structure-027` settles. Take the seed from the solver configuration so that a run is reproducible. Use the evidence result from `rcpsp-evidence`: compute the lower bound before sampling, stop at once if it proves the deadline infeasible, and stop early when the incumbent reaches it.

## Boundaries

- Do not add a genetic algorithm, a profile tree or RCPSP/max scheduling; the brief defers them.
- Do not commit PSPLIB files.

## Done when

- [ ] Multipass and forward-backward have manifests for j30, j60 and j120, and each page has one table comparing both on the same sets.
- [ ] `project.sampling` has a runner adapter, an experimental `algorithms.toml` entry with class `PS|prec|Cmax`, a `campion project` command and a page that defines its budget in decoded schedules.
- [ ] Its schedules pass the checker, are never longer than the deterministic first incumbent, and on small generated projects are never shorter than the oracle's optimum.
- [ ] Two runs with the same seed and budget give the same schedule and node count, and the node count equals the number of decoded schedules.
- [ ] The page reports mean deviation and mean time on j30, j60 and j120 for budgets of 1, 10 and 100 schedules over several shared seeds.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifests; a dirty-checkout warning is expected here.
