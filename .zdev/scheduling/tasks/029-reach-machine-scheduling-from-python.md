+++
schema_version = 1
id = "scheduling-029"
key = "machine-python"
area = "scheduling"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-028"]
+++
# Reach machine scheduling from Python

## Outcome

Every preview algorithm in `campion-machine-scheduling` is available from `campion.machine_scheduling`, with the same results as Rust.

## Context

Follow the `campion.path_search` binding (`bindings/python/campion/path_search.py` and the `campion-python` crate) and ADR 0003. Keep the `.pyi` stubs in step with the extension. Bindings expose preview algorithms only, so the brute-force oracle stays out. Instances and interval sets are new Python objects, built through a builder or read from files. JPS and Carlier also take plain sequences of release dates, processing times and due dates or tails.

## Done when

- [ ] Each solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] An instance built in Python and the same instance read from a file give the same results.
- [ ] JPS returns its Ω witness, and interval partitioning its depth witness.

## Validation

- Run `just check`.
