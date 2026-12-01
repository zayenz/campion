+++
schema_version = 1
id = "scheduling-014"
key = "project-cpp"
area = "scheduling"
status = "done"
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

- [x] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [x] The generated headers are committed.
- [x] A negative-cycle witness and a critical path reach C++ as values a test inspects.

## Validation

- Run `just check`.

## Result

Every preview project scheduling algorithm (cpm, stn, serial_sgs, parallel_sgs, multipass, forward_backward) is bridged to C++ in campion/project_scheduling, with projects and the timetable profile as opaque handles; the STN cycle witness and the critical path reach C++ as inspected values.

Validation:

- just check passed (run in parts): cargo fmt, clippy, workspace and experimental tests, cargo doc, just cpp with ctest 14/14 including campion_project_scheduling, just python 807 passed
- just ffi-check reports the committed headers match generated output
- C++ tests and CLI project tests assert the same results on each committed fixture
