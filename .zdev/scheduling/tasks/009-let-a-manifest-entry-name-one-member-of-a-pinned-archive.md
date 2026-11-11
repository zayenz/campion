+++
schema_version = 1
id = "scheduling-009"
key = "archive-member"
area = "scheduling"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Let a manifest entry name one member of a pinned archive

## Outcome

A `campion-bench` manifest entry can take its instance from one member of a pinned `.tar.gz` archive. The archive is fetched once and checked by its own checksum, and the member is extracted under the entry's name.

## Context

PSPLIB publishes whole sets as archives (`psplib-j30`), while a manifest entry today is one fetched file, and the runner decompresses gzip, xz and zstd but does not unpack archives. Read `crates/campion-bench/src/manifest.rs` (`Source` and the module documentation), `crates/campion-bench/src/cache.rs` and "Benchmarking" in `docs/architecture.md`. Add a source variant with the archive's URL, its sha256 and the member's path inside it. The cache keeps the archive once, checked before it is read. The entry's `sha256` covers the extracted member, which is stored under the entry's `name`, so its suffix tells the runner the format and any compression as for any other entry. Support `.tar.gz` only, which PSPLIB offers.

## Done when

- [ ] A test with a local `.tar.gz` fixture fetched through a `file://` URL extracts the named member under the entry's name and runs it.
- [ ] A wrong archive checksum, a missing member and a wrong member checksum are each refused with an error naming the entry, before anything reads the file.
- [ ] Several entries sharing one archive fetch it once.
- [ ] `crates/campion-bench/src/manifest.rs` and the "Benchmarking" section of `docs/architecture.md` document the source, both checksums and how the extracted file is named.

## Validation

- Run `just rust`.
