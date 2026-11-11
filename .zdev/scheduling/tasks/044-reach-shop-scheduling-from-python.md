+++
schema_version = 1
id = "scheduling-044"
key = "shop-python"
area = "scheduling"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-043"]
+++
# Reach shop scheduling from Python

## Outcome

Every preview algorithm in `campion-shop-scheduling` is available from `campion.shop_scheduling`, with the same results as Rust.

## Context

Follow the `campion.path_search` binding (`bindings/python/campion/path_search.py` and the `campion-python` crate) and ADR 0003. Keep the `.pyi` stubs in step with the extension. Bindings expose preview algorithms only, so the brute-force oracle stays out. Shop instances are new Python objects, built through a builder or read from files, and a solution is returned as machine orders with start times.

## Done when

- [ ] Each solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] An instance built in Python and the same instance read from a file give the same results.

## Validation

- Run `just check`.
