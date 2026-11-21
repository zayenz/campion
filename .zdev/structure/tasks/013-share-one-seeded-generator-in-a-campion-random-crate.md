+++
schema_version = 1
id = "structure-013"
key = "campion-random"
area = "structure"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Share one seeded generator in a campion-random crate

## Outcome

One crate, `campion-random`, holds the SplitMix64 generator that every family's instance generators use, and no family keeps a private copy.

## Context

The user chose a separate crate on 2026-11-14, so `campion-core` stays vocabulary only. `SplitMix64` is defined privately in `campion-graph/src/random.rs`, `campion-clustering/src/random.rs` and the `generators.rs` of flow, clique, pbqp, project-scheduling and stable-matching; `campion-testkit/src/lib.rs` computes the same stream. The copies have drifted: pbqp and project-scheduling draw a bounded value with `next() % bound`, clique draws a percentage with `next() % 100`, and the others use rejection. Benchmark manifests pin each generator's output by checksum, and generated manifests are checked in tier 1, so every stream must stay bit-identical. Keep the modulo draw as a separately named method, used only by the generators that already use it, with a doc comment saying it is biased and why it stays. The crate sits in the foundation layer and is published, because published families depend on it through `generators`. A family crate created later, such as `campion-network`, uses `campion-random` from the start. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Boundaries

- Change no generated instance.
- Add no distribution or sampling helper that no current generator uses.

## Done when

- [x] `campion-random` exists with the generator, the rejection draw and the named modulo draw, and a test pins the first outputs of each against written reference values.
- [x] No crate under `crates/` defines its own SplitMix64.
- [x] No manifest, checksum or known value changes, and the manifest tests pass.
- [x] The crate table and repository layout in `docs/architecture.md` list the crate.

## Validation

- Run `just check`.

## Result

Added the campion-random crate with the shared SplitMix64 generator (new, next_u64, skip, rejection draw below, biased modulo draw below_biased) and replaced every private copy across the family crates and testkit, keeping each generated stream unchanged.

Validation:

- just check exited 0 (fmt, clippy -D warnings, workspace tests including campion-random tests and doc-test, experimental clustering, docs, Python and C++)
- cargo check passes for clique, flow, pbqp, machine-scheduling, project-scheduling and stable-matching with --no-default-features and with --features generators
- Independent verification passed against snapshot Wff9086090494cff1 with no findings
