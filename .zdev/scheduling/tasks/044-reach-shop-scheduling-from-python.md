+++
schema_version = 1
id = "scheduling-044"
key = "shop-python"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-043"]
+++
# Reach the flow-shop solvers from Python

## Outcome

The flow-shop solvers that `scheduling-043` promoted, `shop.johnson` and `shop.neh`, are available from `campion.shop_scheduling`, with the same results as Rust.

## Context

Follow the `campion.path_search` binding (`bindings/python/campion/path_search.py` and the `campion-python` crate) and ADR 0003. Keep the `.pyi` stubs in step with the extension. Bindings expose preview algorithms only, so the brute-force oracle stays out. The job-shop solvers join the module after their own promotion, in scheduling-058; shape the instance and solution types so that job and open shops fit without a breaking change. Shop instances are new Python objects, built through a builder or read from files, and a solution is returned as machine orders with start times.

## Done when

- [x] Each solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [x] An instance built in Python and the same instance read from a file give the same results.

## Validation

- Run `just check`.

## Result

campion.shop_scheduling reads or builds a shop, solves flow shops with Johnson's rule and NEH, and gives the makespan lower bound; stubs type the shop names, and the pages show a Python example.

Validation:

- cargo clippy -p campion-python --all-targets --locked -- -D warnings: exit 0
- just python: 918 passed, ty and ruff clean
- Independent verifier: 300 random shops matched the CLI; both stub findings fixed and rechecked
