+++
schema_version = 1
id = "scheduling-004"
key = "rcpsp-max-format"
area = "scheduling"
status = "open"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["scheduling-001"]
+++
# Read RCPSP/max files through Iris

## Outcome

`campion-project-scheduling` reads RCPSP/max instances in the ProGen/max `.sch` layout through an Iris spec, behind `formats`, mapping their time lags onto the model's generalised precedences.

## Context

Read "Formats" and "Fetch-only sources" in the brief and "Model semantics (2026-11-11)". ProGen/max writes a maximum lag d from i to j as a negative lag −d from j to i, which is the model's own precedence (j, i, −d). The instance sets and their layout are on the TU Clausthal project-generator pages that PSPLIB links to (https://www.om-db.wi.tum.de/psplib/data.php). Check the layout against a fetched file, and never commit fetched files; the fixture is hand-made. `stn` reads these files for temporal consistency and ignores the resources. The adapter chooses the reader by the format the runner passes. This task adds no manifest.

## Done when

- [ ] A hand-made `.sch` fixture reads into the model, with its activities, durations, demands and capacities.
- [ ] Tests assert the lag mapping: each positive lag is a precedence (i, j, l), and each negative lag, a maximum lag, becomes a precedence with a negative weight.
- [ ] A malformed file gives a typed error that names the line, and a file the builder refuses gives the builder's error.

## Validation

- Run `just rust`.
