+++
schema_version = 1
id = "pbqp-107"
key = "hard-track"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Add a hard pairwise track and a toulbar2 baseline on the compiler track

## Outcome

A manifest of pairwise instances that the default configuration does not solve within the standard limit exists, toulbar2's results on the compiler track are recorded, and timing runs follow a stated noise rule.

## Context

The tracks cannot rank the next changes. The pairwise track is solved 43 of 43 at PAR2 1.17 s, and the compiler track is 25 of 30 identically under every configuration (`docs/algorithms/pbqp-dfs-bab-wdeg-edac.md`). The Objective in `brief.md` names CELAR, ProteinDesign, PIC2011 and OpenGM, but those instances appear only in the one-off study in [persistency-measure.md](../background/persistency-measure.md) §2, which already loads their evalgm `.uai` and `.wcsp` copies. No toulbar2 result on the 30 compiler instances is recorded anywhere. Recorded runs were single runs on a machine whose load average reached 617. Follow "Evaluation" in `brief.md`, including its load rule. QAPLIB instances of size 12 to 16 are a further source through the reader `pbqp-103` added. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Boundaries

- Change no solver code.
- Fetch instances; commit none beyond tiny fixtures.

## Done when

- [ ] `benchmarks/pbqp-hard.toml` holds checksummed public instances with known optima or best bounds, of which the default configuration leaves at least ten unsolved at the manifest's limit.
- [ ] A background file records toulbar2 at its defaults on every compiler-track instance: status, cost, bound, nodes and time, with version, settings and commit.
- [ ] The record of both runs states the load average before and after and the spread of three repeats on at least five instances.

## Validation

- Run `just rust`; the manifest loads in the manifest test.
- Run `just bench benchmarks/pbqp-hard.toml` and `just toulbar2-reference benchmarks/pbqp-compiler.toml` as the brief's load rule allows.
