+++
schema_version = 1
id = "scheduling-010"
key = "psplib-j30"
area = "scheduling"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-008", "scheduling-009"]
+++
# Read PSPLIB .sm files and benchmark multipass on j30

## Outcome

`campion-project-scheduling` reads PSPLIB single-mode `.sm` files through an Iris spec, and `benchmarks/project-multipass-j30.toml` runs multipass on the j30 set fetched from PSPLIB, with its known optima.

## Context

Read "Formats" and "Fetch-only sources" in the brief. PSPLIB's licence was not found, so instances are fetched into the bench cache and never committed; the test fixture is hand-made in the PSPLIB layout. The layout is described on PSPLIB's site (https://www.om-db.wi.tum.de/psplib/, "format.php"). On 2026-11-11, PSPLIB published each set as one archive (`download_dataset.php?set=j30&mode=sm&format=tgz`) and the optima as one file (`download_solution.php?set=j30&mode=sm&type=opt`). Name each instance as an archive member, using the source that `archive-member` adds. In PSPLIB files every finish-start precedence becomes (i, j, p_i) under the brief's "Model semantics (2026-11-11)". The adapter reads the native format and `.sm`, choosing by the format the runner passes.

## Done when

- [ ] The spec reads a hand-made `.sm` fixture into the model, with its precedences as (i, j, p_i), and a malformed file gives a typed error naming the line.
- [ ] `campion project rcpsp` works on an `.sm` file.
- [ ] `benchmarks/project-multipass-j30.toml` covers every j30 instance as a member of the pinned archive, with PSPLIB's optimum as `known.optimum`. Its header cites the sources, the date and the fetch-only rule, and it runs through `campion-bench` with no contradiction.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/project-multipass-j30.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-project`.
