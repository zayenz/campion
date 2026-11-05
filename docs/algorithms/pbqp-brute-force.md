# PBQP brute-force solver

Maturity: preview. The module is `campion_pbqp::brute_force`, reached through
the facade as `campion::pbqp::brute_force`, and its id in run records is
`pbqp.brute_force`.

## What it does

`brute_force::solve` tries every assignment of options to nodes and keeps the
cheapest. A finished search proves its answer: the outcome is optimal, or
infeasible if every assignment has an infinite cost. Among assignments of equal
cost it keeps the first in lexicographic order, so its answer is deterministic.
Costs are summed from the original tables, so the reported cost is in the
scale of the instance.

If `Limits` stop the search early, the outcome is feasible with the best
assignment so far, or unknown if none had a finite cost.

## Its limit

`MAX_ASSIGNMENTS` is 2^30 (1,073,741,824). The number of assignments is the
product of the nodes' option counts. Above the limit `solve` returns
`TooManyAssignments` without searching, so 30 nodes with two options each are
accepted and 31 are refused. On the command line this prints an error and exits
with code 1.

The solver does no pruning or reduction, so its time grows with the number of
assignments and the size of the instance. At the rates measured below, an
instance at the limit would take a few minutes.

## When to use it

Use it for small instances, and as the family's oracle: to get a proven optimum
to compare other solvers and tests with. It is not a practical solver for
instances of real size.

## Command line

```sh
cargo run --release -p campion-cli -- pbqp solve crates/campion-pbqp/tests/fixtures/tiny.pbqp
```

```text
status: Optimal
cost: 1.750000
assignment: 1 1
```

`campion pbqp solve` reads a `.pbqp` file, which may be compressed as `.gz`,
`.xz` or `.zst`, and solves it with `i64` costs. `--json` prints the run record
instead of the summary, and `--help` lists the exit codes. The command sets no
time limit, so it runs until the search finishes.

## Measured results

`benchmarks/results/pbqp-generated.jsonl` holds the recorded runs of
`benchmarks/pbqp-generated.toml`, which has a 60-second time limit. They were
measured at commit `344d7dc9` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. To regenerate them, run this from a clean
checkout. Writing to the results file directly would change a tracked file
before the run starts, and the lines would say the checkout was dirty.

```sh
just bench > /tmp/pbqp-generated.jsonl
mv /tmp/pbqp-generated.jsonl benchmarks/results/
```

| Instance | Assignments | Optimum | Seconds |
|---|---:|---:|---:|
| `uniform-12-1` | 3,456 | -267 | 0.004 |
| `uniform-12-2` | 55,296 | -1023 | 0.005 |
| `uniform-16-1` | 331,776 | -789 | 0.051 |
| `uniform-16-2` | 221,184 | -1644 | 0.037 |
| `uniform-20-1` | 15,925,248 | -1337 | 3.128 |
| `uniform-20-2` | 2,654,208 | -1732 | 0.673 |

All six runs finished with a proven optimum. The manifest's known optima came
from this solver, so agreement with them catches regressions but does not
validate the solver. The solution checker and fixtures with hand-computed
optima do that.
