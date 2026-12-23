# Lower bounds for RCPSP

`campion_project_scheduling::lower_bounds` bounds the makespan of a classical
resource-constrained project scheduling problem (RCPSP) from below. It has two
parts:

- `lower_bound` returns max(LB0, LB1). The RCPSP heuristics, `Heuristic`,
  sampling, the runner adapters, the `campion project` commands and the Python
  and C++ bindings all report this bound beside their schedules and draw their
  infeasibility and optimality conclusions from it.
- `interval_energy` returns an interval-energy bound of at least max(LB0, LB1),
  with a witness that `Project::check_energy_witness` replays from the project
  alone. It is a separate function: no heuristic, command or binding uses it.

All bounds ignore the value of the project's deadline and hold for every
schedule that meets the precedences and the capacities. A deadline below the
critical path duration is still refused as an error.

## LB0 and LB1

LB0 is the critical path duration, the makespan with every resource ignored,
which `cpm::solve` finds. LB1 is the largest, over the resources, of the energy
that the activities demand, the sum of demand times duration, divided by the
capacity and rounded up. They take O(n + m) and O(n R) time for n activities,
m precedences and R resources, and follow Valls, Ballestín and Quintanilla
(2005).

## The interval-energy bound

The bound tests candidate horizons H. It refuses a project that is not
classical RCPSP, one with a lag below the duration of its first activity, with
`SgsError::LagBelowDuration`, and passes on the critical path method's errors
as `SgsError::Cpm`.

**Start intervals.** One run of `cpm::solve` gives each activity i its earliest
start est_i and its tail, the longest path from i to the end of the project
with its own duration p_i included. In a schedule that finishes by H, activity
i starts in [est_i, lst_i] with lst_i = H − tail_i. This is the precedence
relaxation at deadline H; the tails do not depend on H, so the bound needs no
further CPM runs.

**Minimum work.** Inside a window [a, b), activity i runs for at least

W_i = max(0, min(b − a, p_i, est_i + p_i − a, b − lst_i))

time units, the smaller of its overlaps with the window when it starts at
est_i and when it starts at lst_i. The overlap is a concave function of the
start, clamped at 0, so these two starts give its minimum. The task that asked
for this experiment gave the form p_i − max(0, a − est_i) − max(0, lct_i − b),
with lct_i = lst_i + p_i. It is also sound but weaker when the window lies
strictly inside [est_i, lct_i): with est 0, lct 100, p 10 and the window
[5, 95), it gives 0 where W gives 5. The bound uses W.

**Rejection.** If the sum over the activities of their demand on resource r
times W_i exceeds the capacity of r times b − a, no schedule finishes by H, and
H + 1 is a lower bound.

**Windows.** On each resource, the windows start at the est_i and lst_i, and
end at the earliest and latest finishes, of the activities of positive duration
that demand it. The scan goes through the resources, then the starts, then the
ends, in ascending order, and stops at the first window that rejects H.

**Horizons.** The search starts at H = max(LB0, LB1). When a window rejects H,
a binary search finds the last horizon that the same window still rejects; the
energy a fixed window needs never grows with H, since only the b − lst_i terms
change. The search continues from one past that horizon and stops at the first
horizon that no window rejects, which is the bound. The jump keeps the number
of scans low when times are large. On a project of two activities, multiplying
every time by 1000 raised it from 3 to 33, and by 10⁶ to 67. With steps of 1,
it would grow with the rise, so about 1000-fold and 10⁶-fold.

**Cost.** One scan over the windows of resource r, which k_r activities demand,
takes O(k_r³) time, and the bound makes one scan per rejecting window plus one
more, each followed by a binary search of O(k_r log H). It allocates per call
and offers no caller-owned workspace.

This is the energetic reasoning of Baptiste, Le Pape and Nuijten (2001),
restricted to a subset of the windows and used as a bound only: it narrows no
start time, which in a constraint model is vallmo's work.

### The witness and its checker

`EnergyBound` holds the value and, when the bound rose above max(LB0, LB1), an
`EnergyWitness` for value − 1: the rejected horizon, the resource, the window
[start, end), and each activity whose work inside the window is positive, with
that work.

`Project::check_energy_witness` shares no code with the bound. It finds its own
heads and tails by relaxing every precedence in rounds until nothing changes,
requires the horizon to be at least every head plus tail, checks that each
contribution names a distinct activity whose work is at most its overlap with
the window at both its head and its latest start, and requires the demanded
energy to exceed the capacity times the window's length. It reports the first
failure as a `lower_bounds::Violation`. Because the bound records the exact
minimum, raising any work by 1 makes the checker reject the witness.

### Tests

`crates/campion-project-scheduling/tests/lower_bounds.rs` checks:

- On 30 generated projects of 8 activities, the bound never exceeds the
  brute-force oracle's optimum and never falls below max(LB0, LB1). On the 5 of
  them where it rises, the checker accepts its witness.
- On a hand-built project of optimum 8, where max(LB0, LB1) is 7, the bound is
  8 with an exact witness.
- The checker rejects a witness whose work is raised, whose activity is
  repeated, whose contributions are removed, whose horizon is raised or lowered
  by 1, or whose resource does not exist.
- The bound refuses a project with a lag below a duration and is 0 for an empty
  project.

## Measurement on PSPLIB

The PSPLIB manifests `benchmarks/project-forward-backward-{j30,j60,j120}.toml`
hold the 480 j30, 480 j60 and 600 j120 instances, of 30, 60 and 120 jobs on four
resources, with each entry's optimum or, for open instances, PSPLIB's best
heuristic makespan. For each instance, a harness outside the repository read
the file with `formats::psplib`, computed max(LB0, LB1) and the interval-energy
bound, replayed every witness with the checker, and ran `forward_backward::solve`.
The gap of an instance is the entry's value minus max(LB0, LB1). On open
instances the value is at least the optimum, so the gap closed is understated
there.

These figures were measured with the change that added this experiment, on top
of commit `de419480`, on an Apple M1 Max with 10 logical cores and 64 GiB of
memory, running macOS, with rustc 1.98.1 and the default release profile.
Five rounds each timed `forward_backward::solve` and `interval_energy` once per
instance, alternating which ran first by round. Other jobs kept the load
average at about 400, so the times were measured under load: each is the
median, with the range in brackets, over the five rounds of the mean time per
instance, and the ratio is taken within each round. The counts do not depend on
the load.

| Set | Rose | Mean rise (max) | Gap closed | Bound meets value | FB proved optimal | Bound (ms) | Forward-backward (ms) | Bound / FB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| j30 | 145 of 480 | 2.95 (9) | 428 of 2610 (16.4%) | 18 | 17 | 0.36 (0.19–0.56) | 0.27 (0.20–0.63) | 0.9 (0.7–1.8) |
| j60 | 100 of 480 | 3.54 (12) | 354 of 2071 (17.1%) | 9 | 4 | 1.46 (0.87–2.35) | 0.68 (0.63–1.22) | 2.1 (1.0–3.5) |
| j120 | 333 of 600 | 4.73 (15) | 1574 of 5668 (27.8%) | 2 | 1 | 11.68 (9.38–13.86) | 2.24 (1.50–2.51) | 5.5 (4.4–7.8) |

- **Rose** counts the instances whose bound exceeds max(LB0, LB1). The mean and
  largest rise are over those instances.
- **Bound meets value** counts the instances with a gap that the bound closes
  completely. On j120 one of them, `j12024_1.sm`, is an open entry: the bound of
  93 proves PSPLIB's best makespan of 93 optimal.
- **FB proved optimal** counts the forward-backward schedules that the bound
  proves optimal and max(LB0, LB1) did not.

No bound exceeded an entry's value, and the checker accepted all 578 witnesses.

### Keep or remove

The rule was fixed before the measurement, over j60 and j120 together, 1080
instances. The code stays only if the bound rises on at least 54 instances, the
rises add up to at least 5% of the summed gap, and on j120 the median ratio of
the bound's time to forward-backward's is at most 10.

- The bound rose on 433 instances.
- The rises add up to 1928 of the summed gap of 7739, or 24.9%.
- The j120 median time ratio is 5.5.

All three conditions hold, so the code was kept. A follow-up could report the
bound from the heuristics in place of max(LB0, LB1). That would change their
reported bounds and outcomes and the binding documentation, so it is left to a
separate task.

## References

- V. Valls, F. Ballestín and S. Quintanilla, Justification and RCPSP: A
  technique that pays, European Journal of Operational Research 165(2), 2005:
  the LB0 and LB1 bounds.
- P. Baptiste, C. Le Pape and W. Nuijten, Constraint-Based Scheduling: Applying
  Constraint Programming to Scheduling Problems, Kluwer, 2001: energetic
  reasoning on cumulative resources.
- R. Kolisch and A. Sprecher, PSPLIB - A project scheduling problem library,
  European Journal of Operational Research 96, 1996: the j30, j60 and j120 sets.
