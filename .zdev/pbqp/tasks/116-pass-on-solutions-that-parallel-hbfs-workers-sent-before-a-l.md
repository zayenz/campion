+++
schema_version = 1
id = "pbqp-116"
key = "phbfs-limit-solutions"
area = "pbqp"
status = "done"
complexity = "routine"
afk = true
priority = "high"
slice = "search"
blocked_by = []
+++
# Pass on solutions that parallel HBFS workers sent before a limit

## Outcome

The parallel HBFS master passes on every improving solution a worker sent before a limit stopped the search, so one-thread phbfs reports the same solutions as sequential HBFS; only the observer's own stop request silences further solutions.

## Context

`exact::tests::parallel_hbfs::one_thread_repeats_sequential_hbfs` fails about one run in four on main (d5cef40): phbfs at one thread observes costs [3, 2] where sequential HBFS observes [3, 2, 1], with equal status, solution, nodes and certificate. Workers share `Control` with the master, so a worker can reach the node limit while its earlier `Report::Solution` messages are still queued. The master's `handle` then sets `is_stopping` from `control.must_stop()` on one message and drops the queued solutions, although the incumbent accepted them and the outcome contains them. Tests `an_observer_that_breaks_stops_every_parallel_worker` and its portfolio twin require that an observer that asked to stop sees no further solution, so that part of the guard stays. The flake also made `just check` fail on pbqp-079's combined tree.

## Boundaries

- No change to leasing, the pool, bound reporting or the claimed outcome.
- An observer that requests a stop still sees no further solutions.

## Done when

- [x] `Master::handle` passes on solutions unless the observer requested a stop, and the module doc and the `is_stopping` doc say so.
- [x] A scripted master schedule in `search/phbfs/tests.rs` shows solutions queued before a limit stop reaching the observer, and fails without the change.
- [x] The proptest seed that reproduced the race is kept in `parallel_hbfs.proptest-regressions`, and the property passes repeatedly.

## Validation

- Run `just rust`.

## Result

The parallel HBFS master now passes on every improving solution a worker sent before a limit stopped the search, so one-thread phbfs reports the same solutions as sequential HBFS. Only the observer's own stop request silences further solutions, which keeps the observer-stop tests. A scripted master schedule covers the race and fails without the change, and the proptest seed that reproduced it is kept.

Validation:

- one_thread_repeats_sequential_hbfs failed 3 of 12 runs on d5cef40 and passed 12 of 12 with the fix; the verifier passed it 10 more times. cargo test -p campion-pbqp in release, clippy with -D warnings, cargo fmt --check and git diff --check pass.
