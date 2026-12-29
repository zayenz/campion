+++
schema_version = 1
id = "pbqp-142"
key = "revisit-parked"
area = "pbqp"
status = "done"
complexity = "standard"
priority = "low"
blocked_by = []
+++
# Revisit parked pbqp tasks

## Outcome

Each parked task is either rewritten around a named caller, workload or benchmark and unparked, or closed as won't-do.

## Context

This attended gate holds the parked pbqp tasks that have no natural trigger task (external review, 2026-12-12). Today these are pbqp-134, register symmetry during DFS, whose measured result and reason for parking stand under its title, and pbqp-093, reading OpenGM order-2 HDF5 instances in Rust. For pbqp-093, the review proposes closing it: the OpenGM order-2 sets are also published as UAI in evalgm's `CVPR/CVPR_uai.tar.xz` ([instances-and-formats.md](../background/instances-and-formats.md); [hard-track.md](../background/hard-track.md) §3 notes that manifest archives must be `.tar.gz`), so no instance is reachable only through HDF5. Closing it would reverse the user decision of 2026-11-10, recorded in brief D8 and the later slice, that Campion reads `.h5` directly with libhdf5 as a system build dependency. Ask the user. If they close it, remove the HDF5 sentences from D8, the S7 row of D14 and the later slice; if they keep it, name the instances or caller it serves and unpark it.

## Boundaries

- Decisions only: no code changes.
- Change only parked tasks blocked by this gate and the brief text that describes them.

## Done when

- [x] The user has decided each parked task blocked by this gate, and each is rewritten and unparked or closed as won't-do with the decision recorded in its Result.
- [x] `brief.md` and the slice briefs describe the outcome.

## Validation

- Run `zdev check pbqp --format json`.
- Run `git diff --check`.

## Result

The user kept both parked tasks on 2026-12-29: pbqp-134 is unparked with its early gate waived, and pbqp-093 stays with libhdf5 as a system build dependency and follows pbqp-090.

Validation:

- zdev check --format json: ok; git diff --check: clean
