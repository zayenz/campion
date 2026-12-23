# Seeded sampling over activity lists

Maturity: experimental. The module is `campion_project_scheduling::sampling`, and its id in
run records and `algorithms.toml` is `project.sampling`. The facade reaches it as
`campion::project_scheduling::sampling` with the default `project-scheduling` feature. Its
α|β|γ class is PS|prec|Cmax: renewable resources, finish-to-start precedences and the
makespan. Python and C++ do not reach it while it is experimental.

## What it does

Sampling is a heuristic for the classical resource-constrained project scheduling problem
(RCPSP). `sampling::solve(&project, options, limits)` starts from the schedule of
[forward-backward improvement](project-forward-backward.md), the first incumbent. It then
repeats three steps until its budget or the time limit runs out, or its schedule meets the
lower bound:

1. Draw an activity list at random, biased by a priority rule, in which every activity comes
   after its predecessors.
2. Decode the list with the [serial scheme](project-serial-sgs.md).
3. Improve the decoded schedule by double justification, as forward-backward does, until a
   round no longer shortens it.

It keeps the shortest schedule it has seen, so its schedule is never longer than the
forward-backward schedule. `sampling::Options` holds the `rule` (LFT by default), the budget
`max_schedules` (1,000 by default) and the `seed` (0 by default). The same options and
budget give the same schedule and node count on every run. The method is the regret-based
biased random sampling with the serial scheme that Kolisch (1996) evaluated, here started
from forward-backward and with every sample justified.

## The biased rule

Each list is built one position at a time from the eligible activities, those whose
predecessors are all listed. The rule gives activity j a key v(j), smaller for a higher
priority, as the serial scheme uses: the latest finish for LFT, the latest start for LST, minus
the total successor count for MTS, and minus the rank positional weight for GRPW. With worst
the largest key among the eligible activities, activity j is drawn with probability

    w(j) / Σ w,   w(j) = (worst − v(j)) + 1,

so the activity of lowest priority keeps a small chance. One draw is made at every position,
even when one activity is eligible. Hartmann and Kolisch (2000, section 2.2) give the regret
form |v(j) − worst| + ε with ε > 0 and report that Kolisch (1996) used it with the serial
scheme under LFT. The constant ε = 1 and the exponent 1 on the weight are Campion's choice.
Kolisch (1996) was not available to check them against, so the match with its values is
*Unverified*. The weights are summed in 128 bits and drawn without bias, so large keys cannot
overflow.

## The budget

The work unit is one serial decode: one sampled list, or one direction of one double
justification. The budget is the smaller of `Options::max_schedules` and `Limits::nodes`,
and `statistics.nodes` counts the decodes made, never more than the budget. The search checks
the budget and the time limit before each decode. Unless its schedule meets the bound or the
time limit stops it, it spends the whole budget, so the node count equals the budget.

The forward-backward start is outside the budget, and a time limit does not stop it. It makes
the eight passes of [multipass](project-multipass.md), four serial decodes and four parallel
schedules, and then two decodes per justification round, of which there are at least two: at
least 12 passes before the first counted decode. The times below include the start.

A budget of 0 returns the forward-backward schedule. A budget of 1 decodes one sampled list
and does not justify it. A budget of 2 also justifies it to the right, and that step's
schedule, read forwards in time, is a candidate too. Every sampled schedule is justified, not
only promising ones.

## Outcomes and errors

The report draws the same conclusions as the other RCPSP heuristics from max(LB0, LB1) of
`campion_project_scheduling::lower_bounds`:

- a bound above the deadline makes the project infeasible before any decode, with 0 nodes;
- a schedule that meets the bound is optimal, and the search stops as soon as it finds one,
  at the start or after any decode;
- a schedule that misses the deadline leaves the outcome unknown, with the bound;
- any other schedule is feasible, with the bound.

Sampling accepts what the schemes accept and returns their `SgsError`: `LagBelowDuration` for
a precedence (i, j, l) with l < p_i, which includes every negative or maximum lag, and `Cpm`
for a cycle or times beyond the range of the critical path method.

## Tests

- On generated projects, under every budget of 0, 1, 2, 3, 10 and 100, each schedule passes the
  project's checker, is no longer than the forward-backward schedule and no shorter than
  max(LB0, LB1).
- On small generated projects, its makespan is never below the brute-force oracle's optimum.
- The same seed and budget repeat the report, and different seeds give different schedules.
- While the bound is not met, the node count equals the budget, whichever of `max_schedules`
  and `Limits::nodes` is tighter, and a zero budget returns the forward-backward schedule.
- A deadline below the bound is infeasible with 0 nodes, a start at the bound is optimal with 0
  nodes, and a project whose bound sampling reaches stops before its budget.
- A maximum lag is refused, sampling shortens forward-backward on some generated projects, and
  priority weights whose sum passes 2^64 still give a checked schedule.
- The runner adapter records the rule, the budget and the seed, accepts a node limit, and
  draws the same deadline conclusions as the other heuristics.

## Command line

```sh
cargo run --release -p campion-cli -- project rcpsp crates/campion-project-scheduling/tests/fixtures/rcpsp.project --algorithm sampling --seed 1 --max-schedules 100
```

```text
status: Feasible
cost: 8
assignment: 2 0 5 7
lower bound: 6
```

`campion project rcpsp` reads Campion's native project format, which
`crates/campion-project-scheduling/formats/project.md` specifies, or a PSPLIB single-mode file
if the name ends in `.sm`. Either may be compressed as `.gz`, `.xz` or `.zst`. `--rule` picks
the rule that biases the draws, `--max-schedules` the budget of decodes, 1,000 by default, and
`--seed` the seed, 0 by default. The `cost` line gives the makespan, the `assignment` line each
activity's start in file order, and the `lower bound` line max(LB0, LB1).

`--json` prints the run record instead of the summary. The solver's configuration holds the
`rule` and `max_schedules`, the record's `seed` the seed, and `statistics.nodes` the decodes.
A deadline below max(LB0, LB1) makes the project infeasible, with exit code 3, and a schedule
that misses a later deadline leaves the status unknown. A file that cannot be read, a project
that is not classical RCPSP and a cycle of precedences print an error and exit with code 1.

## Rust

```rust
use campion_core::{Limits, SolutionChecker};
use campion_project_scheduling::serial_sgs::Rule;
use campion_project_scheduling::{Project, forward_backward, sampling};

let mut builder = Project::builder();
let crane = builder.add_resource(2)?;
let lift = builder.add_activity(1)?;
let place = builder.add_activity(1)?;
let weld = builder.add_activity(3)?;
builder.set_demand(lift, crane, 1)?;
builder.set_demand(place, crane, 2)?;
builder.set_demand(weld, crane, 1)?;
builder.add_precedence(lift, place, 1)?;
let project = builder.build()?;

let options = sampling::Options { rule: Rule::Lst, max_schedules: 50, seed: 7 };
let report = sampling::solve(&project, options, Limits::default())?;
assert!(report.statistics.nodes <= 50);
let solution = report.outcome.solution().unwrap();
assert!(solution.cost() <= forward_backward::solve(&project)?.makespan);
assert_eq!(project.check(solution), Ok(()));
```

## Benchmarks

The search stops at the lower bound, so it often spends less than its budget. On the sweep
below, with a budget of 100 decodes, it made 55.6 decodes per instance on average on j30, 40.1
on j60 and 76.3 on j120, including the instances whose forward-backward start already met the
bound.

For context, Hartmann and Kolisch (2000, Table 1) report Kolisch's serial sampling under LFT
on j30 at 5.58% above the optimum with 1 schedule, 0.83% with 1,000 and 0.53% with 5,000. The
1-schedule figure is the deterministic single pass, not a sampled schedule. Those runs start from no schedule, justify nothing and count every schedule, so they do not
compare directly with the rows below.

### Multipass, forward-backward and sampling on PSPLIB

This section is the same on the [multipass](project-multipass.md),
[forward-backward](project-forward-backward.md) and [sampling](project-sampling.md) pages. Each
method has a manifest per PSPLIB set: `benchmarks/project-multipass-j30.toml`,
`benchmarks/project-forward-backward-j30.toml` and `benchmarks/project-sampling-j30.toml`, and
the same three for j60 and j120. They hold the 480 instances of the j30 set, the 480 of j60 and
the 600 of j120, of 30, 60 and 120 jobs on four resources. Each j30 entry records its proven
optimum. Each j60 and j120 entry records PSPLIB's best heuristic makespan as `best_known`, or
as `known.optimum` where PSPLIB's published lower bound meets it: 382 j60 and 90 j120
instances. PSPLIB states no licence, so `campion-bench` fetches each set's archive into its
cache and takes each instance from it; nothing is committed. A makespan below an optimum, or a
lower bound above an entry's value, would contradict the manifest.

These figures were measured with the change that added `project.sampling`, on top of commit
`44ad59b0`, on an Apple M1 Max with 10 logical cores and 64 GiB of memory, running macOS, with
rustc 1.98.1 and the manifests' 60-second time limit. The sweep ran five rounds in turn. Each
round ran, on each set, multipass, forward-backward, and sampling with budgets of 1, 10 and 100
decodes, with seed s in round s, for s from 0 to 4. Multipass and forward-backward gave the same
makespans in every round.

The deviation is the makespan's excess over the entry's optimum or `best_known`, in percent,
averaged over the set. Reached counts the entries whose value the makespan meets. For sampling,
both are the means over the five seeds, with the range over the seeds in brackets. Other jobs
kept the load average between about 370 and 400, so the times were measured under load: each is the
median, with the range in brackets, over the five rounds of the mean solve time, and the ratio
to multipass is taken within each round. The deviations and counts do not depend on the load.
A sampling row's time includes the forward-backward start, but its budget counts only the
decodes after the start.

| Set | Method | Mean deviation | Reached | Mean time (ms) | Time / multipass |
|---|---|---:|---:|---:|---:|
| j30 | multipass | 2.15% | 302 of 480 | 0.26 (0.12–0.34) | 1.0 |
| j30 | forward-backward | 1.74% | 318 of 480 | 0.43 (0.26–0.52) | 2.0 (0.8–2.9) |
| j30 | sampling, 1 decode | 1.72% (1.71–1.73) | 319.6 (318–321) | 0.47 (0.33–0.52) | 1.8 (1.5–3.1) |
| j30 | sampling, 10 decodes | 1.51% (1.47–1.54) | 330.0 (325–334) | 0.40 (0.28–0.53) | 1.8 (1.1–2.5) |
| j30 | sampling, 100 decodes | 1.00% (0.96–1.03) | 361.6 (358–367) | 1.54 (1.14–1.81) | 6.3 (4.4–10.1) |
| j60 | multipass | 3.13% | 305 of 480 | 0.60 (0.28–0.86) | 1.0 |
| j60 | forward-backward | 2.37% | 314 of 480 | 0.74 (0.48–1.05) | 1.2 (0.6–3.7) |
| j60 | sampling, 1 decode | 2.36% (2.36–2.37) | 314.6 (314–315) | 1.00 (0.80–1.25) | 1.7 (1.0–4.4) |
| j60 | sampling, 10 decodes | 2.22% (2.21–2.26) | 321.4 (318–327) | 0.96 (0.89–1.80) | 1.6 (1.0–4.0) |
| j60 | sampling, 100 decodes | 1.90% (1.87–1.92) | 339.4 (338–341) | 2.77 (1.95–2.99) | 4.7 (3.2–8.1) |
| j120 | multipass | 8.25% | 120 of 600 | 2.03 (1.21–2.20) | 1.0 |
| j120 | forward-backward | 6.40% | 148 of 600 | 2.65 (2.49–3.08) | 1.3 (1.2–2.1) |
| j120 | sampling, 1 decode | 6.39% (6.39–6.40) | 148.0 (148–148) | 2.46 (2.35–3.56) | 1.2 (1.1–2.5) |
| j120 | sampling, 10 decodes | 6.23% (6.20–6.24) | 154.6 (152–157) | 3.96 (3.18–5.24) | 1.8 (1.6–3.4) |
| j120 | sampling, 100 decodes | 5.83% (5.80–5.85) | 168.0 (166–170) | 11.48 (10.71–14.10) | 5.5 (5.2–11.1) |

All 39,000 runs finished with a feasible or optimal schedule and no contradiction, and each
sampling run used its whole budget unless its schedule met the lower bound. Forward-backward
lowers multipass's mean deviation by 0.41, 0.76 and 1.85 percentage points on j30, j60 and
j120. Sampling with 100 decodes lowers forward-backward's by a further 0.74, 0.47 and 0.57
points; one decode changes it by less than 0.02 points.

To reproduce the figures, run this from a clean checkout for each set, here j30:

```sh
just bench benchmarks/project-multipass-j30.toml > target/project-multipass-j30.jsonl
just bench benchmarks/project-forward-backward-j30.toml > target/project-forward-backward-j30.jsonl
just bench benchmarks/project-sampling-j30.toml > target/project-sampling-j30.jsonl
```

Each sampling entry has `options = { seed = 0, max_schedules = 100 }`, which gives the seed-0
run of the 100-decode rows. The other seeds and budgets come from rewriting that line, as
`perl -pe 's/seed = 0, max_schedules = 100/seed = 3, max_schedules = 10/'` does for seed 3
with 10 decodes.

## References

- R. Kolisch, Serial and parallel resource-constrained project scheduling methods revisited:
  Theory and computation, European Journal of Operational Research 90(2), 1996: regret-based
  biased random sampling with the serial scheme. The page cites it through Hartmann and
  Kolisch (2000), since the paper itself was not available to check.
- S. Hartmann and R. Kolisch, Experimental evaluation of state-of-the-art heuristics for the
  resource-constrained project scheduling problem, European Journal of Operational Research
  127(2), 2000: the regret form of the bias and the comparison budget of 1,000 schedules.
- V. Valls, F. Ballestín and S. Quintanilla, Justification and RCPSP: A technique that pays,
  European Journal of Operational Research 165(2), 2005: double justification.
