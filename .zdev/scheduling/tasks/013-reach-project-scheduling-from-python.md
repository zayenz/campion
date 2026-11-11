+++
schema_version = 1
id = "scheduling-013"
key = "project-python"
area = "scheduling"
status = "open"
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

- [ ] Each solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] A project built in Python and the same project read from a file give the same results.

## Validation

- Run `just check`.
