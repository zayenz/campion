+++
schema_version = 1
id = "structure-018"
key = "ci-green"
area = "structure"
status = "done"
complexity = "standard"
priority = "high"
blocked_by = []
+++
# Get CI green on the current main

## Outcome

The CI workflow passes on the current `main`, and its jobs cache their builds.

## Context

`origin/main` is 156 commits behind the local `main`; the last CI run, on 2026-11-05, failed in every job on the old git dependency on Iris. Linux, Rust 1.88, Python 3.11 to 3.13 and Linux clang-tidy are therefore unchecked for most of the code. `.github/workflows/ci.yml` calls `just rust`, `just msrv`, `just python` and `just cpp`, has no cargo cache, and installs `diplomat-tool` from source on every run. Pushing `main` needs the user's go-ahead, which is why this task is attended. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Done when

- [x] The user has pushed or approved pushing `main`, and a CI run on that commit passes in every job.
- [x] The Rust jobs restore a cargo cache, and `diplomat-tool` is not rebuilt on a warm run.
- [x] The task result records each job's duration.

## Validation

- Read the run with `gh run view`.

## Result

CI is green on main. The user approved pushing main on 2026-11-23. Fix d5ff174 binds a temporary that Rust 1.88 rejected (E0716) in campion-graph tests/traversal.rs, sets CARGO_PROFILE_DEV_DEBUG=0 because the Rust job had run out of runner disk while linking test binaries, adds Swatinem/rust-cache to the rust, msrv, python and cpp jobs, and caches target/tools for diplomat-tool keyed on its version. Run 45262050516 on d5ff174 passed every job. Cold and warm (re-run) durations: Rust format/Clippy/tests/docs 19m20s and 18m00s; Rust 1.88 tests 15m06s and 13m09s; C++ 6m39s and 3m34s; Python 3.11 1m09s and 50s, 3.12 56s and 38s, 3.13 1m08s and 44s, 3.14 1m04s and 43s. On the warm run every job restored its rust-cache, and the diplomat-tool cache hit, so cargo install skipped the build in under a second. The Rust jobs gain little because workspace crates rebuild on every run.

Validation:

- Locally: just msrv and just rust passed; actionlint clean. Independent verifier PASS on the code change. gh run view 45262050516: attempt 1 and attempt 2 both succeeded in all 7 jobs, with cache hits in the attempt 2 log.
