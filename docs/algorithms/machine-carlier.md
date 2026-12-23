# Carlier's branch and bound

Maturity: preview. The modules are `campion_machine_scheduling::carlier` for the model and
`campion_machine_scheduling::unary` for the embeddable workspace, and its id in run records
and `algorithms.toml` is `machine.carlier`. The facade reaches it as
`campion::machine_scheduling::carlier` with the default `machine-scheduling` feature. Its
α|β|γ class is 1|rj|Lmax. Python reaches it as
`campion.machine_scheduling.carlier`, and C++ as
`campion::machine_scheduling::carlier`.

## What it does

Carlier's branch and bound solves 1|rj|Lmax: jobs with release dates r_j, processing times
p_j and due dates d_j on one machine, which runs one job at a time without preemption,
minimising the maximum lateness max (C_j − d_j). The problem is strongly NP-hard, but the
search proves the benchmark instances of up to 10,000 jobs optimal in well under a second.

The search works on the equivalent heads-and-tails form 1|rj,qj|Cmax: job j starts at its
head r_j or later, and after it completes it needs its tail q_j, so the makespan is
max (S_j + p_j + q_j). The tails q_j = −d_j make the makespan the maximum lateness.

It comes in two forms:

- `unary::CarlierWorkspace::solve` takes three slices of heads, processing times and tails,
  one entry per job, and `Limits`. Times may be negative. It is deterministic and, once its
  buffers have grown to the size of a search, free of allocation, so shifting bottleneck
  can call it once per machine with the node budget it has left. After a solve, `sequence`
  gives the jobs of the best schedule in the order the machine runs them, `starts` each
  job's start, `makespan` the makespan with the caller's heads and tails, or `None` without
  jobs, `lower_bound` a lower bound on the optimum, `is_optimal` whether the search closed
  every node, and `statistics` the nodes it evaluated and the time it took.
- `carlier::solve` takes a `campion_machine_scheduling::Instance` and `Limits`, and returns
  a `Report` whose schedule has one piece per job, in job order, with the maximum lateness
  as its cost, 0 without jobs.

The search computes schedules and bounds only. Rules that narrow time windows, such as edge
finding, not-first/not-last and detectable precedences, belong to a constraint solver such
as vallmo.

## The algorithm

Each node of the search holds heads and tails, the caller's raised by the decisions on the
path from the root, and is evaluated in four steps (Carlier 1982):

1. Jackson's preemptive schedule of the node, computed by `unary::JpsWorkspace` with the
   negated tails as due dates, bounds every schedule below the node from below. A node whose
   bound reaches the best makespan found is closed.
2. Schrage's schedule gives a schedule of the node: whenever the machine is free, it starts
   the released job of largest tail, the lowest id among equal tails, and if no job is
   released it waits for the next one. Its starts respect the caller's heads, since a node
   only raises heads, so its makespan with the caller's tails is a real schedule's, and it
   becomes the best schedule if it beats it.
3. Let p be the last job of Schrage's schedule that attains its makespan under the node's
   tails, and its block the jobs that run without idle time up to p. If no job of the block
   before p has a smaller tail than p, the block's bound min r + Σp + min q equals the
   makespan, the schedule is optimal for the node, and the node is closed.
4. Otherwise let c be the last such job and J the jobs after c up to p. Every schedule
   better than Schrage's runs c before all of J or after all of J. One child puts c after
   J, raising its head to min r(J) + p(J); the other puts it before J, raising its tail to
   p(J) + min q(J). Each child's bound is the largest of the node's bound, the bound of J,
   the bound of J with c and the single bound r_c + p_c + q_c, all with the child's heads
   and tails.

The search goes depth first, into the child of lower bound first, and into the child that
puts c after J among equal bounds. It keeps one copy of the heads and tails and an undo
trail of the values each decision replaced, so a node is a decision and a bound, not a copy
of the jobs. A node takes O(n log n) time for n jobs.

## Limits

The workspace and the model solver honour `Limits`. Each evaluated node counts as one
search node, and the root, with Schrage's schedule of the caller's jobs, is always
evaluated, so every solve returns a schedule. A zero node budget, or an expired time limit,
therefore reports one node and Schrage's schedule: `Optimal` if the root closes the search,
and otherwise `Feasible` with the root's bound. A pending node whose bound already reaches
the best makespan is dropped without counting. When the node or time limit is reached
before every node is closed, the result is the best schedule with the lower bound
min(best makespan, smallest bound of a pending node), which is below the makespan, so the
outcome is `Feasible` and never `Optimal`. Under a node limit the result is the same on
every run.

## Outcomes and errors

There is no α|β|γ dispatcher, so `carlier::solve` checks its own class and returns
`SolveError::OutsideClass` with a `ClassError` naming the first reason it finds:

- `MachineEnvironment` for anything but `Machines::Single`;
- `Precedences` if the instance has precedences;
- `Objective` with the required and the found objective for anything but
  `Objective::MaxLateness`;
- `Preemption` if the instance allows preemption, which `machine.jps` solves.

It returns `SolveError::TimeRange` if the release dates, due dates and processing times
are too large for the search, as below.

`CarlierWorkspace::solve` returns a `CarlierError` for slices it cannot search safely:

- `LengthMismatch` with the three lengths unless the slices have one entry per job each;
- `NegativeProcessingTime` with the job and its time;
- `TimeRange` if 4·(max |r_j| + max |q_j| + Σ p_j) is above `i64::MAX`. A pushed node keeps
  r_j + p_j + q_j of each job below the root's makespan, so every raised head and tail,
  every schedule time and every bound of the search stays within that range.

After an error the workspace holds the result of no jobs.

## Tests

- On generated instances of up to eight jobs, the schedule passes the instance's checker
  and its maximum lateness equals the brute-force oracle's, with the outcome `Optimal`.
- On instances of up to seven jobs with heads and tails on both sides of zero, through the
  slices, the makespan equals the least makespan over every job order, and the starts
  respect the heads and the sequence.
- On an instance where Schrage's schedule is 11 late and the optimum 2, and on generated
  instances, the search branches; a node limit of one keeps Schrage's schedule as `Feasible`
  with a bound at most the oracle's optimum.
- Through the command line, a node limit of 5 on `hard-release-lateness.machine` gives a
  `Feasible` record with a lower bound below its maximum lateness and at most 5 nodes, and
  the run without limits proves an optimum that lies between the two.
- A warm workspace gives the same result as a fresh one, and a counting-allocator test
  shows that it repeats a solve that branches without allocating.
- An instance on identical or uniform machines, with a precedence, with another objective
  or with preemption gets its `ClassError`, due dates that are too large get `TimeRange`,
  and slices of mismatched lengths, with a negative processing time, or with values that
  could overflow get their `CarlierError`.

## Command line

```sh
cargo run --release -p campion-cli -- machine solve crates/campion-machine-scheduling/tests/fixtures/release-lateness.machine --algorithm carlier
```

```text
status: Optimal
cost: 2
assignment: 5@0 1@0 3@0
```

`campion machine solve` reads Campion's native machine-scheduling format, which
`crates/campion-machine-scheduling/formats/machine.md` specifies, and which may be
compressed as `.gz`, `.xz` or `.zst`. The `cost` line gives the maximum lateness and the
`assignment` line each job's start as `start@machine`, in job order. `--algorithm` is
required; `--help` lists the other algorithms.

`--json` prints the run record instead of the summary, with each placement as an object of
`machine` and `start`, and `statistics.nodes` the nodes the search evaluated, here 3.
`--help` lists the exit codes. A file that cannot be read and an instance outside the class
print an error and exit with code 1.

`--node-limit N` stops the search after N evaluated nodes and `--time-limit SECONDS` after
that many seconds. A stopped search prints status `Feasible`, its best schedule and a
`lower bound` line. On `hard-release-lateness.machine`, in the same fixtures directory,
the search needs 244 nodes to prove the optimum 107; with `--node-limit 5` it prints

```text
status: Feasible
cost: 108
assignment: 164@0 57@0 125@0 117@0 96@0 135@0 72@0 39@0 83@0 24@0 150@0 31@0 141@0 103@0 158@0 173@0 192@0 75@0 99@0 2@0
lower bound: 106
```

## Rust

Depend on `campion-machine-scheduling`, or on the facade, which re-exports it as
`campion::machine_scheduling` with the default `machine-scheduling` feature.

```rust
use campion_core::Limits;
use campion_machine_scheduling::JobId;
use campion_machine_scheduling::unary::CarlierWorkspace;

let mut workspace = CarlierWorkspace::new();
workspace.solve(&[0, 1], &[10, 1], &[-100, 0], Limits::default())?;
assert_eq!(workspace.makespan(), Some(2));
assert_eq!(workspace.sequence(), [JobId::new(1), JobId::new(0)]);
// A node budget stops the search, here after the root, with Schrage's schedule.
let budget = Limits { nodes: Some(1), ..Limits::default() };
workspace.solve(&[0, 1], &[10, 1], &[-100, 0], budget)?;
assert_eq!(workspace.makespan(), Some(11));
assert_eq!(workspace.lower_bound(), Some(2));
assert!(!workspace.is_optimal());
```

## Python

`campion.machine_scheduling.carlier` takes an `Instance`, and `carlier_times` takes the
heads, processing times and tails as sequences, as `CarlierWorkspace::solve` does. Both take
an optional `time_limit` in seconds and `node_limit`. This is the command line's hard
fixture, stopped after 5 nodes:

```python
from campion import machine_scheduling

instance = machine_scheduling.read_machine("crates/campion-machine-scheduling/tests/fixtures/hard-release-lateness.machine")

result = machine_scheduling.carlier(instance, node_limit=5)
print(result.status, result.value, result.lower_bound, result.statistics.nodes)
```

```text
Status.Feasible 108 106 5
```

`machine_scheduling.read_machine` reads uncompressed files only, unlike the command line,
and `machine_scheduling.InstanceBuilder` builds the same instance in Python. The result is a
`CarlierSchedule`: `status` is `Status.Optimal` when the search closed every node and
`Status.Feasible` when a limit stopped it, `schedule` is a `Schedule` with one piece per job
in job order, `value` is its maximum lateness, or for `carlier_times` its makespan,
`lower_bound` is the least bound of the pending nodes, equal to `value` when optimal, and
`statistics` has the nodes evaluated and the seconds elapsed; all but the seconds match
Rust's exactly. Everything that Rust refuses raises `ValueError` with Rust's message. Python
has no checker, so to check a result, use Rust's. The solve releases the GIL and stops at
the first limit reached.

## C++

`campion::machine_scheduling::carlier` takes a `machine_scheduling::Instance`. This is the
command line's fixture:

```cpp
#include <campion/machine_scheduling/Instance.hpp>
#include <campion/machine_scheduling/CarlierSchedule.hpp>
#include <campion/machine_scheduling/Schedule.hpp>
#include <campion/machine_scheduling/free_functions.hpp>

namespace machine_scheduling = campion::machine_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-machine-scheduling/tests/fixtures/hard-release-lateness.machine */;
auto instance = machine_scheduling::Instance::read(bytes).ok().value();

auto result = machine_scheduling::carlier(*instance, std::nullopt, 5).ok().value();
// After 5 nodes, result->status() is Status::Feasible, value() is 108, lower_bound()
// 106 and statistics().nodes 5.
```

`Instance::read` reads uncompressed files only, unlike the command line, and
`machine_scheduling::InstanceBuilder` builds the same instance in C++, with job ids as
`size_t` values counting from zero in the order of addition. `carlier` takes an optional
time limit in seconds and node limit, and a negative or unrepresentable time limit gives
`SolveError::InvalidTimeLimit`. The result is a `CarlierSchedule`: `status` is
`Status::Optimal` when the search closed every node and `Status::Feasible` when a limit
stopped it, `schedule` is a `Schedule` with one piece per job in job order, `value` is its
maximum lateness, `lower_bound` is the least bound of the pending nodes, equal to `value`
when optimal, and `statistics` has the nodes evaluated and the seconds elapsed; all but the
seconds match Rust's exactly. An instance outside the class gives the `SolveError` that
names the reason, such as `SolveError::WrongObjective`, and the builder reports what it
refuses as a `BuildError`. C++ has no checker, so to check a result, use Rust's.

The embeddable search is a `machine_scheduling::CarlierWorkspace`, created once with
`CarlierWorkspace::create` and reused: `solve` takes spans of heads, processing times and
tails and the same two limits, as `CarlierWorkspace::solve` does in Rust, and `sequence`,
`starts`, `makespan`, `lower_bound`, `is_optimal` and `statistics` read the last solve's
result. Spans of different lengths give `SolveError::LengthMismatch`; after a refused solve
the workspace holds the result of no jobs, except that a refused time limit leaves the last
result in place.

## Benchmarks

`benchmarks/machine-carlier.toml` holds four instances from
`campion_machine_scheduling::generators::generate`: 8, 100, 1,000 and 10,000 jobs on one
machine without preemption, with processing times up to 100, release dates up to about half
the expected total work and due dates up to a little more than it. Each known value is a
regression value, the solver's own proven result at the commit that added it, with status
`Optimal` and the bound equal to the cost. The manifest test solves each instance again,
checks the schedule with the instance's checker, confirms the 8-job optimum with the
brute-force oracle and compares the result with the run record. Results are not committed.

These figures were measured at commit `eaf96ec` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is that
of the solve alone, from one run of each instance. Other work kept the load average near 520
during the runs, so the times are noisy and show orders of magnitude only; the values and
their checks do not depend on load. To reproduce them, run this from a clean checkout:

```sh
just bench benchmarks/machine-carlier.toml > target/machine-carlier.jsonl
```

| Instance | Jobs | Maximum lateness | Nodes | Microseconds |
|---|---:|---:|---:|---:|
| `single-machine-lmax-8-1.machine` | 8 | 214 | 4 | 20.958 |
| `single-machine-lmax-100-1.machine` | 100 | 2,346 | 50 | 590.291 |
| `single-machine-lmax-1000-1.machine` | 1,000 | 22,255 | 110 | 17,640.166 |
| `single-machine-lmax-10000-1.machine` | 10,000 | 244,502 | 42 | 90,391.458 |

All four runs finished as optimal, with the bound equal to the cost and no contradiction,
and each matched its regression value. The brute-force oracle confirms the 8-job optimum.
The three larger instances are those of `benchmarks/machine-jps.toml` without preemption,
and each value equals the preemptive optimum that [Jackson's preemptive
schedule](machine-jps.md) proves there. That optimum is a lower bound for the non-preemptive
problem, so these three values are proven optimal independently of Carlier's own bound.

## References

- J. Carlier, The one-machine sequencing problem, European Journal of Operational Research
  11(1), 1982.
- L. Schrage, Obtaining optimal solutions to resource constrained network scheduling
  problems, unpublished manuscript, 1971: the schedule Carlier uses as an upper bound
  (cited after Carlier, *Unverified*).
- P. Brucker, Scheduling Algorithms, Springer: the single-machine chapter, on 1|rj|Lmax.
