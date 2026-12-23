+++
schema_version = 1
id = "scheduling-033"
key = "shop-formats"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-031"]
+++
# Read job-shop, Taillard and native shop files

## Outcome

`campion-shop-scheduling` reads the OR-Library and JSPLIB job-shop layout through Iris's `jobshop` spec, Taillard's layouts through a new spec, and a native format for flow, job and open shops through its own spec with a hand-written writer, behind `formats`.

## Context

Read "Formats" in the brief, "Instance formats" in `docs/architecture.md` and ADR 0005. The `jobshop` spec and its README are in `~/gecode/iris/formats/jobshop`. The `gecode-iris` 0.1.0 crate does not ship that format library, so copy `jobshop.iris` into `crates/campion-shop-scheduling/formats/` with its MIT and Gecode notices (`~/gecode/iris/formats/GECODE-LICENSE.md`). That spec numbers machines from 0 and requires every job to use every machine once. Taillard's job-shop layout is a times matrix and then a machines matrix, numbered from 1 (brief). His flow-shop files hold a times matrix per instance; check the layout against a fetched file. Taillard's files hold several instances each, and `taillard-generator` reads them for its check. So the library readers return every instance of a file, and a single-instance entry point refuses a file with several with a typed error; the adapter (`shop-oracle`) and the command (`johnson`) use that entry point. Never commit fetched files; fixtures are hand-made.

## Done when

- [x] A hand-made file with two instances reads as two instances through the library API, and the single-instance reader entry point refuses it with a typed error.
- [x] Hand-made fixtures in the job-shop, Taillard job-shop and Taillard flow-shop layouts read into the model, and the copied `jobshop` spec gives the results its README describes for its cases.
- [x] Generated flow-, job- and open-shop instances round-trip through the native format, which has a written specification with a grammar in `crates/campion-shop-scheduling/formats/`.
- [x] A malformed file in any layout gives a typed error that names the line.

## Validation

- Run `just rust`.

## Result

campion-shop-scheduling reads the OR-Library and JSPLIB job-shop layout, Taillard's flow-shop and job-shop layouts, and a native shop format with a writer and a written grammar.

Validation:

- just rust passed before the rebase and the line-number fix; the crate's tests, clippy with and without default features, and docs passed after them
- Independent verifier: PASS after one correction to the line reported for a refused job
