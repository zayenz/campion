# The dynamic program over job subsets

Maturity: experimental. The module is `campion_machine_scheduling::subset_dp`, which is its
final path, and its id in run records and `algorithms.toml` is `machine.subset_dp`, with
class 1‖ΣwjTj. It is the bounded exact reference for later weighted-tardiness solvers, and
stays experimental until one of them needs it promoted; the promotion of the other
machine-scheduling algorithms does not wait for it. The facade reaches it as
`campion::machine_scheduling::subset_dp` with the default `machine-scheduling`
feature. It has no Python or C++ interface yet.

## What it does

The program solves 1‖ΣwjTj: jobs with processing times p_j, due dates d_j and weights
w_j ≥ 0 on one machine, minimising the weighted tardiness Σ w_j·max(0, C_j − d_j). The
problem is strongly NP-hard, and the program takes time and memory exponential in the
number of jobs, so it serves small instances only. It refuses more than 23 jobs. The
OR-Library sets wt40, wt50 and wt100 are far beyond it; they belong to a later solver.

Given a `campion_machine_scheduling::Instance` and `Limits`, `subset_dp::solve` returns a
`Report` whose outcome is:

- `Optimal`, with one piece per job in job order, back to back from time 0, and the
  weighted tardiness as its cost, or 0 without jobs;
- `Unknown` without a bound, if a time or node limit stopped the program before it reached
  the full set of jobs.

Each evaluated non-empty subset counts as one search node, so a complete solve of n jobs
visits 2ⁿ − 1 nodes.

## The algorithm

If the jobs of a subset S run first, the last of them completes at P(S), the sum of their
processing times, whatever their order. So the least cost F(S) of running S first is

- F(∅) = 0;
- F(S) = min over j in S of F(S \ {j}) + w_j·max(0, P(S) − d_j),

and F of all jobs is the optimum (Held and Karp, 1962). The program indexes the subsets by
bit masks, job j being bit j, and fills one `i64` per subset in increasing order of mask,
which puts every S \ {j} before S. It keeps no parent table: it recovers the order by
replaying the minimum from the full set downwards, choosing the lowest job id among the
jobs that achieve it, and runs the jobs in that order. It takes O(n·2ⁿ) time for n jobs.

## The byte limit

The table takes 8·2ⁿ bytes for n jobs. Before allocating it, the program computes that size
with checked arithmetic, and refuses an instance whose 2ⁿ does not fit in 64 bits or whose
table would take more than `subset_dp::MAX_TABLE_BYTES`, 2^26 bytes or 64 MiB. That
admits up to 23 jobs, whose table takes exactly 64 MiB and which a release build solves in
about a third of a second. The program allocates nothing else that grows with 2ⁿ.

## Outcomes and errors

`solve` returns a `SubsetDpError`:

- `OutsideClass` with a `ClassError` naming the first reason the instance is not
  1‖ΣwjTj:
  - `MachineEnvironment` for anything but `Machines::Single`, including parallel machines;
  - `ReleaseDates` if some job has a release date after 0;
  - `Precedences` if the instance has any precedence;
  - `Objective` with the required and the found objective for anything but
    `Objective::WeightedTardiness`.
- `TableTooLarge` with the number of jobs, whose table of 8·2^jobs bytes exceeds the
  limit. Its message names that size.

A refusal is an error rather than an `Unknown` outcome, since `Unknown` carries no reason
and would read as a solve that the limits stopped. The runner reports the error as a failed
solve, and a solve that the limits stopped as a run record with status `unknown`.

The instance builder requires a due date for every job under the weighted tardiness. A
preemptive instance is accepted, since without release dates preemption cannot lower the
objective on one machine, and the schedule does not preempt. The optimum is a function of
the instance, so permuting the jobs leaves it unchanged.

## Tests

- On small generated 1‖ΣwjTj instances the cost agrees with the brute-force oracle
  `machine.brute_force`, and the schedule passes the instance's checker.
- A property test shows that adding the jobs in another order leaves the optimum unchanged.
- A node limit and a zero time limit each stop the program with an `Unknown` outcome.
- An instance on two identical machines, with a release date, with a precedence or with
  another objective gets its `ClassError`, and 24 and 64 jobs get `TableTooLarge`.
- Through the runner, 24 jobs are a failed solve that names the refusal, while a node or
  time limit gives a run record with status `unknown`.

## Command line

```sh
cargo run --release -p campion-cli -- machine solve crates/campion-machine-scheduling/tests/fixtures/tardiness.machine --algorithm subset-dp
```

```text
status: Optimal
cost: 4
assignment: 4@0 1@0 0@0
```

`campion machine solve` reads Campion's native machine-scheduling format, which
`crates/campion-machine-scheduling/formats/machine.md` specifies, and which may be
compressed as `.gz`, `.xz` or `.zst`. The `cost` line gives the weighted tardiness and the
`assignment` line each job's placement in file order as `start@machine`. `--json` prints
the run record instead of the summary, and `--help` lists the exit codes. `--node-limit N`
and `--time-limit SECONDS` stop the program, which then prints status `Unknown` and exits
with code 4. A file that cannot be read, an instance outside the program's class and one
whose table is too large print an error and exit with code 1:

```text
error: cannot solve twenty-four-jobs-tardiness.machine: the dynamic program needs 8·2^24 table bytes for 24 jobs, more than its limit of 67108864 bytes
```

## Rust

Depend on `campion-machine-scheduling`, or on the facade, which re-exports it as
`campion::machine_scheduling` with the default `machine-scheduling` feature.

```rust
use campion_core::{Limits, Status};
use campion_machine_scheduling::{Instance, Machines, Objective, subset_dp};

let mut builder = Instance::builder(Machines::Single, Objective::WeightedTardiness);
for (processing_time, due_date, weight) in [(2, 2, 1), (3, 4, 2), (1, 2, 3)] {
    let job = builder.add_job(processing_time)?;
    builder.set_due_date(job, due_date)?;
    builder.set_weight(job, weight)?;
}
let instance = builder.build()?;

// Job 2 first, then job 1 and job 0: only job 0 is late, by 4.
let report = subset_dp::solve(&instance, Limits::default())?;
assert_eq!(report.outcome.status(), Status::Optimal);
assert_eq!(report.outcome.solution().unwrap().cost(), 4);
```

## Benchmarks

`benchmarks/machine-subset-dp.toml` holds five instances from
`campion_machine_scheduling::generators::generate`, of 8, 12, 16, 20 and 23 jobs on one
machine, with processing times up to 100, due dates up to 25 per job, about half the
expected total processing time, and weights up to 10. The largest is at the byte limit.
The manifest test runs each instance, checks the recorded schedule with the instance's
checker and confirms the optimum of the 8-job instance with the brute-force oracle. Results
are not committed. To run them:

```sh
just bench benchmarks/machine-subset-dp.toml > target/machine-subset-dp.jsonl
```

## References

- M. Held and R. M. Karp, A dynamic programming approach to sequencing problems, Journal of
  the Society for Industrial and Applied Mathematics 10(1), 1962.
- J. K. Lenstra, A. H. G. Rinnooy Kan and P. Brucker, Complexity of machine scheduling
  problems, Annals of Discrete Mathematics 1, 1977: 1‖ΣwjTj is strongly NP-hard.
- M. L. Pinedo, Scheduling: Theory, Algorithms, and Systems, Springer.
