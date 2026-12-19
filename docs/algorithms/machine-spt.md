# The shortest processing time rule

Maturity: experimental, on its way to preview. The module is
`campion_machine_scheduling::spt`, which is its final path, and its id in run records and
`algorithms.toml` is `machine.spt`. A later task records its benchmark results and promotes
it with the other machine-scheduling algorithms. The facade reaches it as
`campion::machine_scheduling::spt` with the `machine-scheduling` feature, which is not a
default feature. It has no Python or C++ interface yet.

## What it does

The shortest processing time (SPT) rule solves P‖ΣCj: jobs with processing times p_j on m
identical machines, minimising the total completion Σ C_j. The model has no plain ΣCj
objective, so the rule takes the weighted completion `Objective::WeightedCompletion` with
equal weights, which default to 1. Given a `campion_machine_scheduling::Instance`,
`spt::solve` returns a `ParallelSchedule`:

- `schedule`, one piece per job in job order;
- `value`, the weighted completion of the schedule, or 0 without jobs.

## The algorithm

SPT is [list scheduling](machine-list.md) with the jobs in non-decreasing order of
processing time, ties broken by job id: each job starts on the machine that becomes free
first, the one of lowest id among machines free at once. Sorting dominates, so the rule
takes O(n log n) time for n jobs.

On a machine, the k-th last job delays itself and the k − 1 jobs after it, so it adds
k·p_j to the sum. An optimum therefore pairs the smallest multipliers with the longest
jobs, using each multiplier at most m times, and starting the shortest remaining job
whenever a machine becomes free gives such a pairing (Conway, Maxwell and Miller). With equal weights w,
the weighted completion is w·Σ C_j, so the same schedule is optimal. On one machine, SPT is
[Smith's rule](machine-smith.md) with unit weights.

## Outcomes and errors

There is no α|β|γ dispatcher, so the rule checks its own class and returns a `ClassError`
naming the first reason it finds:

- `NonIdenticalMachines` for uniform or unrelated machines; one machine counts as one
  identical machine;
- `ReleaseDates` if some job has a release date after 0;
- `Precedences` if the instance has precedences;
- `Objective` with the required and the found objective for anything but
  `Objective::WeightedCompletion`;
- `UnequalWeights` if some jobs have different weights, since P‖ΣwjCj is NP-hard.

A preemptive instance is accepted, since preemption cannot lower the total completion
here, and the schedule does not preempt.

## Tests

- On small generated P‖ΣCj instances, the value agrees with the brute-force oracle
  `machine.brute_force`, and the schedule passes the instance's checker.
- One machine counts as one identical machine.
- An instance on uniform machines, with a release date, with a precedence, with another
  objective or with unequal weights gets its `ClassError`.

## Command line

```sh
cargo run --release -p campion-cli -- machine solve crates/campion-machine-scheduling/tests/fixtures/identical-completion.machine --algorithm spt
```

```text
status: Optimal
cost: 7
assignment: 1@0 0@0 0@1
```

`campion machine solve` reads Campion's native machine-scheduling format, which
`crates/campion-machine-scheduling/formats/machine.md` specifies, and which may be
compressed as `.gz`, `.xz` or `.zst`. The `cost` line gives the total completion and the
`assignment` line each job's placement in file order as `start@machine`. `--algorithm` is
required; `--help` lists the other algorithms.

`--json` prints the run record instead of the summary, with each placement as an object of
`machine` and `start`, and `--help` lists the exit codes. A file that cannot be read and an
instance outside the rule's class print an error and exit with code 1.
`statistics.nodes` is zero.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with the
`machine-scheduling` feature.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_machine_scheduling::{Instance, Machines, Objective, spt};

let mut builder = Instance::builder(Machines::Identical { count: 2 }, Objective::WeightedCompletion);
for time in [3, 1, 2] {
    builder.add_job(time)?;
}
let instance = builder.build()?;

let result = spt::solve(&instance)?;
assert_eq!(result.value, 7);
let solution = Solution::new(result.schedule, result.value).unwrap();
assert_eq!(instance.check(&solution), Ok(()));
```

## Benchmarks

`benchmarks/machine-spt.toml` holds three instances from
`campion_machine_scheduling::generators::generate`: 100 jobs on 5 machines, 1,000 on 20 and
10,000 on 100, with processing times up to 100 and unit weights. SPT is exact, and each
known value is a regression value, its own result. The manifest test solves each instance
again, checks the schedule and compares it with the run record. Results are not committed.
The task that promotes machine scheduling records the figures here. To run them:

```sh
just bench benchmarks/machine-spt.toml > target/machine-spt.jsonl
```

## References

- R. W. Conway, W. L. Maxwell and L. W. Miller, Theory of Scheduling, Addison-Wesley,
  1967.
- P. Brucker, Scheduling Algorithms, Springer: the parallel-machine chapter, on P‖ΣCj.
- M. L. Pinedo, Scheduling: Theory, Algorithms, and Systems, Springer: the SPT rule.
