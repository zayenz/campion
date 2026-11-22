# McNaughton's wrap-around rule

Maturity: experimental, on its way to preview. The module is
`campion_machine_scheduling::mcnaughton`, which is its final path, and its id in run
records and `algorithms.toml` is `machine.mcnaughton`. A later task records its benchmark
results and promotes it with the other machine-scheduling algorithms. The facade reaches it
as `campion::machine_scheduling::mcnaughton` with the `machine-scheduling` feature, which is
not a default feature. It has no Python or C++ interface yet.

## What it does

McNaughton's rule solves P|pmtn|Cmax: jobs with processing times p_j on m identical
machines, where a job may be interrupted and resumed on any machine but never runs on two
at once, minimising the makespan. Given a `campion_machine_scheduling::Instance`,
`mcnaughton::solve` returns a `ParallelSchedule`:

- `schedule`, the pieces ordered by job, then start, with each job in one or two pieces;
- `value`, the makespan max(p_max, ⌈Σp / m⌉), or 0 without jobs.

## The algorithm

No schedule completes sooner than C = max(p_max, ⌈Σp / m⌉): the longest job needs p_max
on its own, and the machines share Σp units of work. Since times are integers, so is the
optimum, and the bound rounds up.

The rule fills the machines in turn from time 0 to C, taking the jobs in id order. A job
that does not fit before C on its machine runs to C there, and its rest runs from time 0 on
the next machine. The rest ends before the first piece starts, because p_j ≤ C, so the job
never runs twice at once, and each job is split at most once, at an integer time. The total
work fits in m machines of length C, so no job spills past the last machine. The rule takes
O(n + m) time for n jobs on m machines.

## Outcomes and errors

There is no α|β|γ dispatcher, so the rule checks its own class and returns a `ClassError`
naming the first reason it finds:

- `NonIdenticalMachines` for uniform or unrelated machines; one machine counts as one
  identical machine;
- `ReleaseDates` if some job has a release date after 0;
- `Precedences` if the instance has precedences;
- `Objective` with the required and the found objective for anything but
  `Objective::Makespan`;
- `NonPreemptive` if the instance does not allow preemption, since the schedule preempts.

## Tests

- On generated preemptive instances of up to 30 jobs on up to five machines, the makespan
  equals max(p_max, ⌈Σp / m⌉), the schedule passes the instance's checker and no job has
  more than two pieces.
- An instance on uniform machines, with a release date, with a precedence, with another
  objective or without preemption gets its `ClassError`.

## Command line

```sh
cargo run --release -p campion-cli -- machine solve crates/campion-machine-scheduling/tests/fixtures/identical-preemptive.machine --algorithm mcnaughton
```

```text
status: Optimal
cost: 4
assignment: 0:0-3@0 1:0-1@1 1:3-4@0 2:1-4@1
```

`campion machine solve` reads Campion's native machine-scheduling format, which
`crates/campion-machine-scheduling/formats/machine.md` specifies, and which may be
compressed as `.gz`, `.xz` or `.zst`. The `cost` line gives the makespan and the
`assignment` line each piece as `job:start-end@machine`, ordered by job, then start.
`--algorithm` is required; `--help` lists the other algorithms.

`--json` prints the run record instead of the summary, with each piece as an object of
`job`, `machine`, `start` and `end`, and `--help` lists the exit codes. A file that cannot
be read and an instance outside the rule's class print an error and exit with code 1.
`statistics.nodes` is zero.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with the
`machine-scheduling` feature.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_machine_scheduling::{Instance, Machines, Objective, mcnaughton};

let mut builder = Instance::builder(Machines::Identical { count: 2 }, Objective::Makespan);
for time in [3, 2, 3] {
    builder.add_job(time)?;
}
builder.allow_preemption();
let instance = builder.build()?;

let result = mcnaughton::solve(&instance)?;
assert_eq!(result.value, 4);
let solution = Solution::new(result.schedule, result.value).unwrap();
assert_eq!(instance.check(&solution), Ok(()));
```

## Benchmarks

`benchmarks/machine-mcnaughton.toml` holds three preemptive instances from
`campion_machine_scheduling::generators::generate`: 100 jobs on 5 machines, 1,000 on 20 and
10,000 on 100, with processing times up to 100. The manifest test solves each instance
again, checks the schedule and compares it with the run record. Results are not
committed. The task that promotes machine scheduling records the figures here. To run
them:

```sh
just bench benchmarks/machine-mcnaughton.toml > target/machine-mcnaughton.jsonl
```

## References

- R. McNaughton, Scheduling with deadlines and loss functions, Management Science 6(1),
  1959.
- P. Brucker, Scheduling Algorithms, Springer: the parallel-machine chapter, on
  P|pmtn|Cmax.
- M. L. Pinedo, Scheduling: Theory, Algorithms, and Systems, Springer: McNaughton's
  wrap-around rule.
