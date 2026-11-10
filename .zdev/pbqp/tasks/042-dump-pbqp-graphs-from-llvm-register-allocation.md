+++
schema_version = 1
id = "pbqp-042"
key = "dump"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
slice = "compiler-corpus"
blocked_by = []
+++
# Dump PBQP graphs from LLVM register allocation

## Outcome

A committed, repeatable pipeline builds a pinned LLVM with PBQP graph dumping, compiles a pinned set of redistributable open-source programs with `-regalloc=pbqp`, and produces a non-empty usable corpus of dumped graphs with a checksummed manifest recording provenance and licence per program.

## Context

The compiler track has no real instances; only generated ones and two pbqp-papa graphs exist ([instances-and-formats.md](../background/instances-and-formats.md), Compiler PBQP instances). S0c in `brief.md` and D11 set the sources: the LLVM test-suite and other open-source code, never SPEC. LLVM's `-pbqp-dump-graphs` option is only compiled into builds without `NDEBUG`; confirm whether a release build with assertions suffices before choosing the build type. Campion reads the dumps with `crates/campion-pbqp/src/formats/pbqpgraph.rs`, whose module documentation describes the format and the decimal scale used for i64; `campion pbqp solve` and `campion pbqp convert` take them. The LLVM build and the program sources are large and live outside the repository or under the ignored `target/`.

## Boundaries

- No dumped graphs, LLVM sources or build trees are committed to campion; only the pipeline, its pinned program list and its documentation are.
- Include only programs whose licences allow redistributing derived data, and record each licence.
- Publishing the corpus is the next task; this task produces it locally.

## Done when

- [ ] One documented command reproduces the corpus from a pinned LLVM revision and a pinned program list (source URLs and revisions, build inputs, target triples and flags).
- [ ] The corpus manifest gives each accepted graph a stable identity, its sha256, source program and revision, licence, LLVM revision, target, flags and the decimal scale campion reads it with.
- [ ] Every accepted graph parses and runs through `campion pbqp solve --algorithm rn-llvm`. Rejected dumps are listed separately with reasons and are excluded from the corpus. A run that yields no usable graph fails.
- [ ] The task result reports accepted and rejected counts, the number of programs, and the distribution of node and edge counts, compared with named thresholds from the largest instance of `benchmarks/pbqp-rn-llvm.toml`.

## Validation

- Run the pipeline from scratch twice and compare the manifest checksums.
- Run `just check` if any Rust or Python code changed; otherwise `git diff --check`.
