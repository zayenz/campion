+++
schema_version = 1
id = "clustering-003"
key = "kmeans-command"
area = "clustering"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = ["clustering-001", "clustering-002"]
+++
# Run Lloyd and the oracle from the command line and from manifests

## Outcome

`campion clustering kmeans` runs Lloyd or the oracle on a whitespace-separated points file with k, seed, seeding and iteration cap as options, and `campion-bench` runs clustering manifests for both, with pages and registry entries.

## Context

Read "Run parameters", "Formats", "Solver ids" and "Placement and maturity" in the [brief](../brief.md), and "Runner and command line" and "Instance formats" in `docs/architecture.md`. Copy how `path-search-001` reached its command, manifest, page, registry and facade (its task file is in `.zdev/path-search/tasks/`). The points reader is an Iris spec under `crates/campion-clustering/formats/`, checked with `gecode_iris::iris!` like the specs in `crates/campion-graph/formats/`; it reads one point per line, as in Fränti's files at https://cs.uef.fi/sipu/datasets/. Text input gives `f64` points. The recorded cost is partition SSE as `f64`; the certificate holds labels and centroids. The CLI's solve and summary helpers in `crates/campion-cli/src/main.rs` currently assume `Assignment = Vec<T>`; adapt them for a structured clustering certificate while keeping other families' output unchanged. A generated manifest needs a Gaussian-mixture `Source` in `crates/campion-bench/src/manifest.rs` and a points writer. Registry entries `clustering.brute_force` and `clustering.lloyd` go in `algorithms.toml` following the precedent in the brief; map the family in `crates/campion/tests/registry.rs`. The facade gains `campion::clustering` behind a feature that is off by default.

## Boundaries

- Binary vector formats belong to `vector-formats`.

## Done when

- [x] The reader rejects ragged rows, non-numeric fields and an empty file with typed errors, and reads back what the points writer writes; the clustering writer (one label per line) is demonstrated on a fixture.
- [x] `campion clustering kmeans` prints a summary or, with `--json`, a run record whose labels pass the checker; its exit codes follow the architecture's table; CLI JSON and the bench record hold the same certificate and cost for the same file and options.
- [x] `benchmarks/clustering-lloyd.toml` holds at least three generated Gaussian-mixture instances of rising size, `benchmarks/clustering-brute-force.toml` holds at least three tiny ones, both run through `campion-bench` with no contradiction, and their headers state where their known values come from.
- [x] `docs/algorithms/clustering-lloyd.md` and `docs/algorithms/clustering-brute-force.md` exist, the registry consistency test passes with both entries, and `campion::clustering` is reachable with its feature on and absent from the facade's defaults.

## Validation

- Run `just rust`.
- Run `just bench` on both manifests; a dirty-checkout warning is expected.

## Result

Read and write point and label files through an Iris spec with typed errors; run Lloyd and the brute-force oracle from 'campion clustering kmeans' through the shared runner; add Gaussian-mixture Lloyd and oracle manifests with recomputed known values, algorithm pages, registry entries and an off-by-default clustering facade feature.

Validation:

- just rust passed (fmt, clippy -D warnings, workspace tests, docs -D warnings)
- just bench benchmarks/clustering-lloyd.toml exited 0 with no contradictions
- just bench benchmarks/clustering-brute-force.toml exited 0 with no contradictions
