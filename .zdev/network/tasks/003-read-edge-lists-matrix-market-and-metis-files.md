+++
schema_version = 1
id = "network-003"
key = "network-formats"
area = "network"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["network-002"]
+++
# Read edge lists, Matrix Market and METIS files

## Outcome

`campion-graph` reads and writes whitespace edge lists, Matrix Market coordinate files and METIS graphs, and `graph.triangles` runs on public graphs through a fetch-only manifest with NetworkX-checked triangle counts.

## Context

Read "Formats" and "Benchmark sources are fetch-only" in the [brief](../brief.md), "Formats" in the `graph` [brief](../../graph/brief.md), and "Benchmarking" in `docs/architecture.md`. The DIMACS readers are Iris specs in `crates/campion-graph/formats/` driven from `crates/campion-graph/src/formats/`, and `formats::read` dispatches on the `p` line; follow that pattern. A Matrix Market file announces itself with its `%%MatrixMarket` banner, but METIS and edge lists cannot be told apart by content alone. The runner passes the file's extension to `Adapter::read` (`crates/campion-runner/src/lib.rs`). Content decides first: a `p` line means DIMACS and the banner means Matrix Market. Otherwise the suffix decides: `.txt`, `.edges`, `.el` and `.tsv` are edge lists, `.graph` and `.metis` are METIS, and `.mtx` is Matrix Market. Any other suffix is a typed ambiguity error. Document this table in the `formats` module. Edge-list ids are arbitrary non-negative integers: compact them to dense ids in ascending order of the original id and return the original ids. `symmetric` Matrix Market stores one triangle and `pattern` has no values; an unweighted reading ignores values, and a weighted one accepts `integer` only. METIS lists each edge from both ends and counts it once. Writers are hand-written, as for DIMACS. The runner decompresses only `.gz`, `.xz` and `.zst`, and the cached file is named after the manifest entry, so choose public files it reads directly: SNAP's `.txt.gz` edge lists qualify, while Network Repository's zip and KONECT's tar.bz2 archives do not. `benchmarks/crosscheck.py` reads only plain DIMACS today; its reference reader must learn these layouts and decompress `.gz`, `.xz` and `.zst`.

## Boundaries

- Do not add zip or tar support to the runner or the bench in this task; report a source it rules out.
- Public files are fetched into the bench cache, never committed. Tiny hand-written fixtures may be committed.
- Contributing the specs to the Iris library is outside this area.

## Done when

- [x] Each reader round-trips with its writer on generated graphs the layout can represent, including self-loops and parallel edges; an edge list cannot carry an isolated node, and the docs say so. Committed tiny fixtures cover `#` and `%` comments, sparse original ids, `symmetric` and `general`, `pattern` and `integer` Matrix Market files, and METIS files with and without edge weights.
- [x] Malformed files give a `ReadError` with a line, including a METIS edge listed from one end only, a Matrix Market entry out of range and a declared count that does not match.
- [x] `campion graph triangles` reads all three layouts as well as `p edge`, by the documented table, and a file with an unlisted suffix and neither a `p` line nor a banner gives the ambiguity error.
- [x] `benchmarks/graph-triangles-public.toml` names at least three public graphs from SNAP, KONECT or Network Repository by URL, pins the checksum of each file as fetched, and gives known triangle counts computed by NetworkX. Its header says so and links each dataset's page and terms.
- [x] `just crosscheck` reads the public instances too, decompressing them itself, and recomputes their triangle counts with NetworkX, with no mismatch.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/graph-triangles-public.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-graph-measures`. The run fetches the public files.
- Run `just crosscheck`.

## Result

Read and write SNAP/KONECT edge lists, Matrix Market and METIS graphs with layout detection in formats::read_graph, used by the triangles CLI and runner; add a public SNAP triangles manifest and extend crosscheck.py to compressed files and all layouts.

Validation:

- just rust passed (fmt, clippy -D warnings, tests, rustdoc)
- just bench benchmarks/graph-triangles-public.toml exited 0, matching the known triangle counts 48260, 28339 and 1612010
- just crosscheck exited 0 with 0 mismatches
