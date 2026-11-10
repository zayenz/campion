+++
schema_version = 1
id = "pbqp-043"
key = "publish"
area = "pbqp"
status = "open"
complexity = "routine"
priority = "normal"
slice = "compiler-corpus"
blocked_by = ["pbqp-042"]
+++
# Publish the compiler corpus in its data repository

## Outcome

The compiler corpus is public in a separate data repository, as release assets with a checksummed manifest and a README that records provenance and licences, at URLs campion-bench can fetch.

## Context

Open question 5 in `brief.md` settles hosting: a separate data repository with release assets and a checksummed manifest per program. This needs the user's GitHub account to create the repository and the release, so it is attended work. Use the corpus and manifest from the dump task. campion-bench fetches one file per instance by URL and checks its sha256 (`crates/campion-bench/src/manifest.rs`; `benchmarks/pbqp-public.toml` is an example), so publish in a form that allows per-instance URLs pinned to the release.

## Boundaries

- The user chooses the repository name and owner and approves creating it before anything is published.
- Publish only the accepted graphs from the dump task's manifest.

## Done when

- [ ] The repository exists with a README stating provenance, licences and how to regenerate the corpus with the campion pipeline.
- [ ] The release assets and the published checksum manifest match the local corpus, and a documented sample downloads by its manifest URLs with matching checksums.

## Validation

- Download the documented sample by URL and check the checksums.
