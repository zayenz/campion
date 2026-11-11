+++
schema_version = 1
id = "scheduling-014"
key = "project-cpp"
area = "scheduling"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-012"]
+++
# Reach project scheduling from C++

## Outcome

Every preview algorithm in `campion-project-scheduling` is available from `campion/project_scheduling`, with the same results as Rust.

## Context

Follow the `campion/path_search` bridge in `bindings/cpp`. Run `just ffi-generate` and commit the headers. Projects and the timetable workspace are opaque handles.

## Done when

- [ ] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] The generated headers are committed.
- [ ] A negative-cycle witness and a critical path reach C++ as values a test inspects.

## Validation

- Run `just check`.
