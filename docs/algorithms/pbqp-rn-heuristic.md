# PBQP RN heuristic

Maturity: preview. The module is `campion_pbqp::heuristic`, reached through the
facade as `campion::pbqp::heuristic`. It offers three configurations, each with
its own id in run records:

| Id | RN decision | Selection rule |
|---|---|---|
| `pbqp.rn_llvm` | late | LLVM's rule |
| `pbqp.rn_early_llvm` | early | LLVM's rule |
| `pbqp.rn_early_ratio` | early | lowest spill cost per live edge |

`pbqp.rn_llvm` follows LLVM's PBQP register allocator and is the baseline the
other two are compared with.

## What it does

`heuristic::solve` applies the reductions R0, RE, RI, RII and RM until none
applies. While nodes remain, it takes an RN step at the node the selection rule
picks and reduces again. Backpropagation then gives every node an option.

A late decision disconnects the node and chooses its option during
backpropagation, as LLVM does. An early decision chooses the option at once,
from the costs to the neighbours' live options.

If the reductions alone solve the instance, the result is optimal, and if they
prove it infeasible, the result is infeasible. After an RN step, a solution of
finite cost is feasible, with no proof of optimality. If the heuristic reaches
an infinite cost or empties a domain after an RN step, the result is unknown
and carries no solution, since the instance may still be feasible. Either
result after an RN step carries a lower bound on the optimum: the cost that the
reductions have shown every assignment pays before the first RN step. It costs
nothing to compute and is often weak: where the reductions remove few nodes, it
is little more than the sum of each cost table's least entry. Ties go to the lowest node id, so a
configuration gives the same result on every run. The heuristic ignores time
limits.

## When to use it

Use it for a fast solution of good quality, as in register allocation. Use the
brute-force solver when the optimum is needed and the instance is small.

## Command line

```sh
cargo run --release -p campion-cli -- pbqp solve --algorithm rn-llvm crates/campion-pbqp/tests/fixtures/tiny.pbqp
```

```text
status: Optimal
cost: 1.750000
assignment: 1 1
```

`--algorithm` takes `rn-llvm`, `rn-early-llvm` or `rn-early-ratio`.

## Measured results

These figures come from the three configurations on the 17 generated instances
of `benchmarks/pbqp-rn-llvm.toml`. They were measured at commit `a8a60d76` on an
Apple M1 Max with 10 logical cores and 64 GiB of memory, running macOS. To
reproduce them, run these commands from a clean checkout. The output is
evidence, so it is not committed.

```sh
just bench benchmarks/pbqp-rn-llvm.toml > target/pbqp-rn-llvm.jsonl
just bench benchmarks/pbqp-rn-llvm.toml --solver pbqp.rn_early_llvm > target/pbqp-rn-early-llvm.jsonl
just bench benchmarks/pbqp-rn-llvm.toml --solver pbqp.rn_early_ratio > target/pbqp-rn-early-ratio.jsonl
```

Every run took under 1 ms. Costs are the cost found; the gap columns give each
early configuration's cost minus that of `pbqp.rn_llvm`, so a negative gap is
better.

| Instance | Optimum | `rn_llvm` | `rn_early_llvm` | Gap | `rn_early_ratio` | Gap |
|---|---:|---:|---:|---:|---:|---:|
| `regalloc-10-1` | 2 | 2 | 2 | 0 | 2 | 0 |
| `regalloc-10-2` | -102 | -77 | -102 | -25 | -102 | -25 |
| `regalloc-10-3` | -49 | 115 | -49 | -164 | 32 | -83 |
| `regalloc-10-4` | 8 | 16 | 88 | 72 | 16 | 0 |
| `regalloc-12-1` | -159 | -146 | -159 | -13 | -159 | -13 |
| `regalloc-12-2` | 21 | 21 | 37 | 16 | 37 | 16 |
| `regalloc-60-1` | | -3002 | -3223 | -221 | -3453 | -451 |
| `uniform-12-1` | -267 | -267 | -267 | 0 | -267 | 0 |
| `uniform-12-2` | -1023 | -1023 | -1023 | 0 | -887 | 136 |
| `uniform-16-1` | -789 | -498 | -789 | -291 | -668 | -170 |
| `uniform-16-2` | -1644 | -1524 | -1564 | -40 | -1644 | -120 |
| `uniform-20-1` | -1337 | -1113 | -1218 | -105 | -1146 | -33 |
| `uniform-20-2` | -1732 | -1499 | -1620 | -121 | -1732 | -233 |
| `grid-4x3-1` | 97 | 97 | 97 | 0 | 97 | 0 |
| `grid-4x3-2` | 87 | 91 | 91 | 0 | 91 | 0 |
| `grid-4x4-1` | 126 | 126 | 126 | 0 | 126 | 0 |
| `grid-10x10-1` | | 1111 | 1079 | -32 | 1213 | 102 |

Against `pbqp.rn_llvm`, `pbqp.rn_early_llvm` wins on 9 instances, ties on 6 and
loses on 2. `pbqp.rn_early_ratio` wins on 8, ties on 6 and loses on 3. Of the 15
instances with a known optimum, `pbqp.rn_llvm` reaches it on 6,
`pbqp.rn_early_llvm` on 9 and `pbqp.rn_early_ratio` on 8.

All 51 results pass the solution checker, and no line reports a contradiction.
No cost is below a known optimum, and every `Optimal` result, on
`regalloc-10-1` and `uniform-12-1` in each configuration, equals it. The optima
come from the brute-force solver.
