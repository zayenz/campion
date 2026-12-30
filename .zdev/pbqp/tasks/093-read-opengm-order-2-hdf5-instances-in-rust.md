+++
schema_version = 1
id = "pbqp-093"
key = "opengm-input"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "low"
slice = "later"
blocked_by = ["pbqp-049", "pbqp-090"]
+++
# Read OpenGM order-2 HDF5 instances in Rust

Unparked by the user on 2026-12-29 (pbqp-142), who keeps this much of the decision of 2026-11-10: Campion reads `.h5` directly, although the OpenGM order-2 sets are also published as UAI in evalgm's `CVPR/CVPR_uai.tar.xz` ([instances-and-formats.md](../background/instances-and-formats.md)). It serves users who hold `.h5` models; the UAI copies give independent versions of the same instances to compare with.

## Outcome

campion-pbqp reads order-2 OpenGM `.h5` models with a small HDF5 reader of its own, so the CLI, Python and C++ open them without libhdf5 or any other C library, and a manifest runs a set of OpenGM instances with toulbar2 cross-checks.

## Context

On 2026-11-10 the user chose libhdf5 as a system build dependency. On 2026-12-30 they asked whether Campion could reimplement what it needs instead. The evidence says yes. OpenGM's writer (`marray_hdf5.hxx`, `graphicalmodel_hdf5.hxx`) stores a model as one-dimensional arrays, uncompressed and unchunked, and always with HDF5's default format version. The two published files inspected, `penguin-small.h5` and `triplepoint4-plain-ring.h5`, use superblock 0, symbol-table groups, contiguous layout, little-endian u64 and f64, and no filters. A 76-line Python prototype read both, and 177 of 180 generated files (60 models, each written with superblocks 0, 2 and 3), exactly as h5py does. The other three are copies of one model with more than eight links in a group, written with newer format settings, which store those links in a dense form.

The reader covers what OpenGM writes, with old and new HDF5 libraries: superblocks 0, 2 and 3; object headers 1 and 2 with continuations; groups as symbol tables or link messages; contiguous datasets of the integer and float types OpenGM stores. Everything else is refused with a typed error that names the feature: chunked or compressed data, dense link storage, and so on. The format page gives an `h5repack` command that rewrites such files, once it has been tried.

The reader goes through the existing formats module (`crates/campion-pbqp/src/formats.rs`), as `docs/architecture.md` (Instance formats) asks of binary formats: hand-written in the family crate. Manifests follow `docs/architecture.md` (Benchmarking); [instances-and-formats.md](../background/instances-and-formats.md) lists the families. Read the [later slice](../slices/later.md).

## Boundaries

- Read only what OpenGM files use; this is not a general HDF5 reader, and it is not public API.
- No libhdf5, and no other new dependency.
- Files are untrusted input: a damaged file gives a typed error, never a panic, an endless loop, or an allocation larger than the file justifies.
- Non-pairwise models and unsupported OpenGM function types are rejected with a typed error (Boundaries in `brief.md`).
- No other format changes; text formats keep going through Iris.

## Done when

- [ ] `campion pbqp solve` and `convert` open order-2 OpenGM `.h5` files, and the Python and C++ instance readers accept them, with tests on small fixtures in the old and the new HDF5 format comparing against a hand-built instance and covering the typed rejections.
- [ ] The reader's arrays equal those of libhdf5 on the real files and on generated models, checked once outside the repository.
- [ ] Damaged and truncated files give typed errors under the existing never-panic property test.
- [ ] `crates/campion-pbqp/formats/opengm.md` states the supported HDF5 subset, and `docs/architecture.md` (Instance formats) lists OpenGM among the hand-written binary formats.
- [ ] A manifest of OpenGM order-2 instances exists, and the toulbar2 cross-check agrees on every proven optimum.

## Validation

- Run `just check`, and `just crosscheck-toulbar2` on the new manifest.
