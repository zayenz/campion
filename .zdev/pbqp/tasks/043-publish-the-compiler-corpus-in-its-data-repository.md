+++
schema_version = 1
id = "pbqp-043"
key = "publish"
area = "pbqp"
status = "done"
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

- [x] The repository exists with a README stating provenance, licences and how to regenerate the corpus with the campion pipeline.
- [x] The release assets and the published checksum manifest match the local corpus, and a documented sample downloads by its manifest URLs with matching checksums.

## Validation

- Download the documented sample by URL and check the checksums.

## Result

Published the compiler corpus in the public repository https://github.com/zayenz/campion-pbqp-corpus (main at 5ec75e2, user-approved). The repository holds README.md (provenance, licences, release layout, sample check, regeneration with just pbqp-llvm-corpus), the corpus manifest.json (sha256 6e61e19a…), licences/, subset.json (the published checksum manifest with release URLs) and prepare_release.py. Release v1, pinned to that commit, has 324 assets: campion-pbqp-corpus-v1.tar.zst (40.0 MB, sha256 ce86cd4b…; all 9,403 accepted graphs, zstd 1.5.7 -19 --long=27, deterministic tar) with its .sha256, and 322 subset graphs as <id with / replaced by __>.pbqpgraph.zst (zstd -19, about 7 MB). The subset is the union of 150 evenly spaced ranks by nodes, 150 by edges, and the 15 largest by each, running from 1-node graphs to 4,118 nodes and 94,096 edges. campion: a comment in benchmarks/pbqp-llvm-corpus.toml points to the published corpus.

Validation:

- 5 README sample assets downloaded by subset.json URL with matching sha256; rn-llvm solves them
- Full archive downloaded by URL matches its .sha256 and holds 9,403 graphs, each matching the local manifest
- All 322 subset assets reproduced byte for byte with zstd 1.5.7 -19; release asset names and sizes match subset.json
- git diff --check clean
- Codex verifier full review passed
