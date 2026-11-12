+++
schema_version = 1
id = "clustering-009"
key = "vector-formats"
area = "clustering"
status = "open"
afk = true
blocked_by = ["clustering-003"]
+++
# Read fvecs, bvecs and fbin point files

## Outcome

The clustering commands and manifests read TEXMEX `.fvecs`/`.bvecs` and big-ann-benchmarks `.fbin` files as `f32` points, optionally only their first n rows, and write `.fvecs`.

## Context

Read "Formats" in the [brief](../brief.md). Iris reads text only, so these readers are hand-written (see "Instance formats" in `docs/architecture.md`). `.fvecs`: per vector a little-endian `i32` dimension then that many `f32`; `.bvecs`: the same with `u8` components, converted to `f32`; `.fbin`: an `i32` count and `i32` dimension header then row-major `f32` (format notes at http://corpus-texmex.irisa.fr/ and https://big-ann-benchmarks.com/). The runner already hands adapters decompressed bytes and picks the reader by extension. A `rows` option, on the command and in a manifest entry's `options`, reads only the first n vectors, so a benchmark can use a 100k subset of SIFT1M without a second file.

## Done when

- [ ] Each reader reads a small committed fixture and rejects a truncated file, a dimension that changes between vectors and a non-finite value with typed errors.
- [ ] `.fvecs` round-trips through the writer, and `rows` limits the points read and is recorded in the run record.
- [ ] `campion clustering kmeans` runs on a `.fvecs` fixture with `f32` points.

## Validation

- Run `just rust`.
