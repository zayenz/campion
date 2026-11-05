+++
schema_version = 1
id = "graph-006"
key = "alloc-counter"
area = "graph"
status = "done"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = []
+++
# Add a counting allocator to the testkit

## Outcome

`campion-testkit` offers a counting global allocator that tests use to show a block of code allocates nothing.

## Context

The brief requires matching, flow and SCC workspaces to allocate nothing per call once warmed up, and nothing in the workspace can show that yet. Count per thread, so that parallel tests do not disturb each other. Each test binary installs the allocator with `#[global_allocator]`. Read `crates/campion-testkit/src/lib.rs` for the crate's style.

## Done when

- [x] A test shows the counter sees an allocation in a measured block, and none in a block that only reads.
- [x] Another thread's allocations do not count, shown by a test.

## Validation

- Run `just rust`.

## Result

campion-testkit offers CountingAllocator, a per-thread counting global allocator, and allocations_in, which measures a block.

Validation:

- just rust passed
- just check passed
- just msrv passed
- zdev check graph passed
- git diff --check passed
- Independent verifier passed with no findings: release tests on Rust 1.98.1 and 1.88.0, 200 runs of the thread test, and both mutations caught
