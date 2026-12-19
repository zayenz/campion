+++
schema_version = 1
id = "scheduling-029"
key = "machine-python"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-028"]
+++
# Reach machine scheduling from Python

## Outcome

Every machine scheduling solver that `scheduling-028` promoted to preview is available from `campion.machine_scheduling`, with the same results as Rust. JPS returns its schedule and its Ω witness, and Carlier returns whether its schedule is proven optimal or only feasible, its lower bound from pending nodes, its node count, and accepts a node limit.

## Context

Follow the `campion.path_search` binding (`bindings/python/campion/path_search.py` and the `campion-python` crate) and ADR 0003. Keep the `.pyi` stubs in step with the extension. Bindings expose preview algorithms only, so the brute-force oracle, `machine.subset_dp` and any group that `scheduling-028` left experimental stay out; a later promotion adds them here. Instances and interval sets are new Python objects, built through a builder or read from files. JPS and Carlier also take plain sequences of release dates, processing times and due dates or tails.

The Rust data is already there: `JpsWorkspace::schedule` and `JpsWorkspace::witness` in `crates/campion-machine-scheduling/src/unary.rs`, and `CarlierWorkspace::sequence`, `starts`, `makespan`, `lower_bound`, `is_optimal` and `statistics` in `crates/campion-machine-scheduling/src/unary/carlier.rs`. Use the hard head/tail fixture that `campion machine` uses for Carlier's node limit: with a small node cap the result is feasible with a lower bound below its makespan.

## Done when

- [x] Each exposed solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [x] An instance built in Python and the same instance read from a file give the same results.
- [x] JPS returns its pieces and its Ω witness, and interval partitioning (if promoted) its depth witness.
- [x] On the hard head/tail fixture with a small node limit, Carlier from Python reports a feasible, not optimal, schedule with a lower bound below its makespan and the node count the CLI reports.

## Validation

- Run `just check`.

## Result

Added campion.machine_scheduling exposing the 15 preview machine.* solvers (list scheduling as list_scheduling), with frozen Instance and IntervalInstance built by builders or read from files, typed result objects, JPS with its witness, Carlier with status, lower bound, nodes and limits, and jps_times/carlier_times on plain sequences. Each solver has a pytest on the CLI test's fixture; CLI tests now pin the JPS witness and Carlier's exact node-limit values. Each preview machine page gained a Python section.

Validation:

- Independent verifier PASS (after a stub fix): just python (ruff, ty, 894 pytest), cargo test -p campion-cli --test machine (25), clippy campion-python -D warnings, fmt, git diff --check, all 15 page examples executed; implementer just check passed.
