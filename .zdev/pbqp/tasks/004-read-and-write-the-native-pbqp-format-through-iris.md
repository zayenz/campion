+++
schema_version = 1
id = "pbqp-004"
key = "native-format"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = ["pbqp-002"]
+++
# Read and write the native .pbqp format through Iris

## Outcome

`campion-pbqp` reads `.pbqp` files through an Iris reader spec and writes them by hand, behind the default `formats` feature, with a written format specification.

## Context

Read D8 in `.zdev/pbqp/brief.md`, "Instance formats" in `docs/architecture.md` and ADR 0005. This task adds Iris for the first time. Depend on `gecode-iris` through `git = "ssh://git@github.com/Gecode/iris.git"` pinned with `rev` to `d9e39e3`, as the `structure` brief settles; a fetch from this machine has been tried and works. `~/gecode/iris` holds the source, with examples in its `formats/` directory. Put the spec in `crates/campion-pbqp/formats/`. Gzip handling stays out of this task: `campion-runner` decompresses files before the reader sees them.

## Boundaries

- Do not add CI credentials or vendor Iris. GitHub CI is expected to fail on the private fetch from this task until Iris is public, and local `just check` is the gate.
- Do not change Iris. Report any gap in Iris as a finding.

## Done when

- [x] The format has a written specification with a grammar at `crates/campion-pbqp/formats/pbqp.md`.
- [x] Integer, decimal and float cost headers, `inf`, labels, shared matrices and inline matrices all round-trip through write and read.
- [x] Malformed files return a typed error that names the line.
- [x] The D8 sketch in the brief is replaced by a pointer to the specification.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Added the native .pbqp reader through an Iris spec and a hand-written writer behind the default formats feature, with a written specification, typed line-numbered errors and instance digits. Plain reads use 6 digits for decimal and float files, 0 for int files, and read_with_digits overrides. Replaced the D8 sketch with a pointer to the specification.

Validation:

- just check; just msrv; cargo check -p campion-pbqp --no-default-features; zdev check pbqp; git diff --check; one correction pass on the D2 digits default, then independent recheck pass on snapshot Wad1bc4ab9a867757
