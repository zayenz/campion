+++
schema_version = 1
id = "pbqp-042"
key = "dump"
area = "pbqp"
status = "done"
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

- [x] One documented command reproduces the corpus from a pinned LLVM revision and a pinned program list (source URLs and revisions, build inputs, target triples and flags).
- [x] The corpus manifest gives each accepted graph a stable identity, its sha256, source program and revision, licence, LLVM revision, target, flags and the decimal scale campion reads it with.
- [x] Every accepted graph parses and runs through `campion pbqp solve --algorithm rn-llvm`. Rejected dumps are listed separately with reasons and are excluded from the corpus. A run that yields no usable graph fails.
- [x] The task result reports accepted and rejected counts, the number of programs, and the distribution of node and edge counts, compared with named thresholds from the largest instance of `benchmarks/pbqp-rn-llvm.toml`.

## Validation

- Run the pipeline from scratch twice and compare the manifest checksums.
- Run `just check` if any Rust or Python code changed; otherwise `git diff --check`.

## Result

Added a repeatable LLVM PBQP dump pipeline: just pbqp-llvm-corpus runs benchmarks/pbqp_llvm_corpus.py on the pinned spec benchmarks/pbqp-llvm-corpus.toml. It builds LLVM 23.1.5 (release tarball, sha256 matches the published digest) as Release with assertions, which keeps -pbqp-dump-graphs (inside #ifndef NDEBUG; assertions pass -UNDEBUG), clang and llc only, X86 and AArch64. It compiles 11 redistributable C programs for x86_64- and aarch64-unknown-linux-musl against pinned musl 1.2.5 headers through clang -S -emit-llvm and llc -O2 -regalloc=pbqp -pbqp-dump-graphs, without linking: zlib, bzip2, Lua, SQLite, Mbed TLS, and from the LLVM test-suite 23.1.5 XSBench, RSBench, SimpleMOC, miniGMG, CoMD and SingleSource/Benchmarks/Stanford. Each has a recorded licence; the spec comments give the selection rule and exclusions, and there is no SPEC. Every dump goes through campion pbqp solve --algorithm rn-llvm --json; duplicates and failures are rejected with reasons, and a run with no usable graph fails. The manifest records per graph a stable identity (TARGET/PROGRAM/SOURCE/FUNCTION.ROUND), sha256, program, version, licence, LLVM version, target, clang and llc flags, digits as campion reports them (6), and node and edge counts. Corpus: 446 translation units, 10,341 dumps, 9,403 accepted (629 from the test-suite), 938 rejected duplicates. Nodes min/median/p90/p99/max 1/19/116/582/4118; edges 0/57/806/7725/94096. Against the largest pbqp-rn-llvm.toml instances (grid-10x10-1, 100 nodes; regalloc-60-1, 299 edges), 1,094 graphs exceed 100 nodes and 1,920 exceed 299 edges. The corpus is about 19 GB uncompressed and stays under the ignored target/.

Validation:

- Two from-scratch runs (only downloads and the LLVM build cached) wrote byte-identical manifests, sha256 6e61e19aaabceafc2ddeffa8e17cd1fbae559d3cf11cd9ed11d5b4e1c49916a3; the Codex recheck reproduced it
- git diff --check clean; ruff format, ruff check and ty pass on the script; no Rust changed
- Fresh CMake configure from the scripted options succeeded; a no-usable-graph run exits 1
- Codex full review: one rework finding (LLVM test-suite missing), corrected; focused recheck passed
