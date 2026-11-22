# The longest processing time rule

Maturity: experimental, on its way to preview. The module is
`campion_machine_scheduling::lpt`, which is its final path, and its id in run records and
`algorithms.toml` is `machine.lpt`. A later task records its benchmark results and promotes
it with the other machine-scheduling algorithms. The facade reaches it as
`campion::machine_scheduling::lpt` with the `machine-scheduling` feature, which is not a
default feature. It has no Python or C++ interface yet.

## What it does

The longest processing time (LPT) rule approximates P‖Cmax: jobs with processing times
p_j on m identical machines, minimising the makespan, which is NP-hard. It is a heuristic
with a guarantee: its makespan is at most 4/3 − 1/(3m) times the optimum. Given a
`campion_machine_scheduling::Instance`, `lpt::solve` returns an `Approximation`:

- `schedule`, one piece per job in job order;
- `value`, the makespan of the schedule, or 0 without jobs;
- `lower_bound`, max(p_max, ⌈Σp / m⌉), which no schedule beats.

## The algorithm

LPT is [list scheduling](machine-list.md) with the jobs in non-increasing order of
processing time, ties broken by job id: each job starts on the machine that becomes free
first, the one of lowest id among machines free at once. Sorting dominates, so the rule
takes O(n log n) time for n jobs.

Graham's bound comes from the job j that completes last, which is the shortest job of the
list up to it. If p_j is above a third of the optimum, every machine holds at most two jobs
in an optimum, and LPT is then optimal. Otherwise list scheduling's argument gives a
makespan of at most Σp / m + (1 − 1/m)·p_j ≤ (4/3 − 1/(3m))·optimum. The bound is tight:
on two machines, jobs 3, 3, 2, 2 and 2 give 7 against the optimum 6.

## Outcomes and errors

There is no α|β|γ dispatcher, so the rule checks its own class and returns a `ClassError`
naming the first reason it finds:

- `NonIdenticalMachines` for uniform or unrelated machines; one machine counts as one
  identical machine;
- `ReleaseDates` if some job has a release date after 0;
- `Precedences` if the instance has precedences;
- `Objective` with the required and the found objective for anything but
  `Objective::Makespan`.

A preemptive instance is accepted, and the schedule does not preempt.

## Tests

- On small generated P‖Cmax instances, the schedule passes the instance's checker, its
  makespan is within 4/3 − 1/(3m) of the brute-force oracle's optimum, and the lower bound
  equals max(p_max, ⌈Σp / m⌉) and never exceeds that optimum.
- The tight instance above checks the longest-first order and its makespan of 7.
- An instance on uniform machines, with a release date, with a precedence or with another
  objective gets its `ClassError`.

## Command line

```sh
cargo run --release -p campion-cli -- machine solve crates/campion-machine-scheduling/tests/fixtures/identical-makespan.machine --algorithm lpt
```

```text
status: Feasible
cost: 7
assignment: 3@0 3@1 0@0 0@1 5@0
```

`campion machine solve` reads Campion's native machine-scheduling format, which
`crates/campion-machine-scheduling/formats/machine.md` specifies, and which may be
compressed as `.gz`, `.xz` or `.zst`. The status is `Feasible`, since the rule proves no
optimum. The `cost` line gives the makespan and the `assignment` line each job's placement
in file order as `start@machine`. `--algorithm` is required; `--help` lists the other
algorithms.

`--json` prints the run record instead of the summary, with the lower bound as
`lower_bound` and each placement as an object of `machine` and `start`, and `--help` lists
the exit codes. A file that cannot be read and an instance outside the rule's class print
an error and exit with code 1. `statistics.nodes` is zero.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with the
`machine-scheduling` feature.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_machine_scheduling::{Instance, Machines, Objective, lpt};

let mut builder = Instance::builder(Machines::Identical { count: 2 }, Objective::Makespan);
for time in [1, 1, 2] {
    builder.add_job(time)?;
}
let instance = builder.build()?;

let approximation = lpt::solve(&instance)?;
assert_eq!((approximation.value, approximation.lower_bound), (2, 2));
let solution = Solution::new(approximation.schedule, approximation.value).unwrap();
assert_eq!(instance.check(&solution), Ok(()));
```

## Benchmarks

`benchmarks/machine-lpt.toml` holds the three instances of
`benchmarks/machine-list.toml`: 100 jobs on 5 machines, 1,000 on 20 and 10,000 on 100, with
processing times up to 100, and the same known values. LPT meets the lower bound on the two
larger instances, which proves its makespan optimal there. The manifest test solves each
instance again, checks the schedule and compares it with the run record. Results are not
committed. The task that promotes machine scheduling records the figures here. To run
them:

```sh
just bench benchmarks/machine-lpt.toml > target/machine-lpt.jsonl
```

## References

- R. L. Graham, Bounds on multiprocessing timing anomalies, SIAM Journal on Applied
  Mathematics 17(2), 1969.
- P. Brucker, Scheduling Algorithms, Springer: the parallel-machine chapter.
- M. L. Pinedo, Scheduling: Theory, Algorithms, and Systems, Springer: the LPT rule.
