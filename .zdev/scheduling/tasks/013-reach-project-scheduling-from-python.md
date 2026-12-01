+++
schema_version = 1
id = "scheduling-013"
key = "project-python"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-012"]
+++
# Reach project scheduling from Python

## Outcome

Every preview algorithm in `campion-project-scheduling` is available from `campion.project_scheduling`, with the same results as Rust.

## Context

Follow the `campion.path_search` binding (`bindings/python/campion/path_search.py` and the `campion-python` crate) and ADR 0003. Keep the `.pyi` stubs in step with the extension. Bindings expose preview algorithms only, so the brute-force oracle stays out. Projects are new Python objects, built through a builder or read from the native and PSPLIB formats. Results keep their witnesses: the critical path, the negative cycle and the lower bound.

## Done when

- [x] Each solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [x] A project built in Python and the same project read from a file give the same results.

## Validation

- Run `just check`.

## Result

Python bindings in campion.project_scheduling for the six preview project scheduling algorithms (cpm, stn, serial_sgs, parallel_sgs, multipass, forward_backward), with frozen Project objects from ProjectBuilder or the Rust format readers, witness-carrying results, GIL release, stubs, docs examples and fixture-based pytests.

Validation:

- just rust passed
- just python passed (807 tests)
- just cpp passed
- doc page Python examples print the documented output
- independent verification against snapshot W91f03fbba464855f passed
