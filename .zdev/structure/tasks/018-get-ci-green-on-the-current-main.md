+++
schema_version = 1
id = "structure-018"
key = "ci-green"
area = "structure"
status = "open"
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

- [ ] The user has pushed or approved pushing `main`, and a CI run on that commit passes in every job.
- [ ] The Rust jobs restore a cargo cache, and `diplomat-tool` is not rebuilt on a warm run.
- [ ] The task result records each job's duration.

## Validation

- Read the run with `gh run view`.
