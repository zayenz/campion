+++
schema_version = 1
id = "scheduling-045"
key = "shop-cpp"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-043"]
+++
# Reach the flow-shop solvers from C++

## Outcome

The flow-shop solvers that `scheduling-043` promoted, `shop.johnson` and `shop.neh`, are available from `campion/shop_scheduling`, with the same results as Rust.

## Context

Follow the `campion/path_search` bridge in `bindings/cpp`. Bindings expose preview algorithms only. The job-shop solvers join after their own promotion, in scheduling-059; shape the instance and solution handles so that job and open shops fit without a breaking change. Run `just ffi-generate` and commit the headers. Instances are opaque handles, and solutions return machine orders and start times.

## Done when

- [x] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [x] The generated headers are committed.

## Validation

- Run `just check`.

## Result

campion::shop_scheduling reads or builds a shop, solves flow shops with Johnson's rule and NEH, and gives the makespan lower bound; a panic comes back as SolveError::Panic, and the pages show a C++ example.

Validation:

- cargo clippy -p campion-ffi --all-targets --locked -- -D warnings: exit 0
- just cpp: 19 of 19 ctests, headers current, clang-format and clang-tidy clean
- Independent verifier: 300 random shops matched the CLI under ASan and UBSan; SIZE_MAX machines give SolveError::Panic instead of an abort
