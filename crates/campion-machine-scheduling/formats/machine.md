# The native machine-scheduling format

This is Campion's text format for machine-scheduling instances.
`machine.iris` beside this file is the reader spec for its layout.
`campion_machine_scheduling::formats::machine` reads and writes it.

The format holds everything an `Instance` holds: the machine environment, the
objective, whether preemption is allowed, each job's processing times, release
date, weight and optional due date, the step cost tables of the fmax objective,
and the precedences. Generated benchmark instances are written in it, so the
writer's output is part of the format: the same instance always writes the same
bytes.

## Example

```text
# Three jobs on two uniform machines, minimising the weighted tardiness.
machine-scheduling 3 3 0 1
machines uniform 2 1 2
objective sum-wt
preemption no
job 0 0 2 6
job 1 3 1 4
job 2 0 1 5
due 0 8
due 1 9
due 2 6
precedence 0 2
```

## Lines

A file is UTF-8 text. LF ends a line, and CR before the LF is ignored. The last
LF is optional.

Line order is fixed: the header, the machines, objective and preemption lines,
then the jobs, the due dates, the step tables and the precedences. Every record
is one line. The reader also accepts a machines, objective, preemption, job or
step-table record that continues over several lines, but the writer never
writes one.

Blank lines may appear anywhere. A line whose first character after any spaces,
tabs or CRs is `#` is a comment. There are no trailing comments. Tokens on a line
are separated by spaces or tabs. Keywords are lower case.

Nothing may follow the last precedence except blank lines and comments.

## Header

`machine-scheduling J D S P` gives the number of jobs, due dates, step tables
and precedences. Each count is from 0 to 2147483647, and the file must hold
exactly that many records of each kind.

## Machines

| Line | Environment |
|---|---|
| `machines single` | One machine (1). |
| `machines identical M` | `M` identical machines (P), on which job j takes p_j. |
| `machines uniform M s…` | `M` uniform machines (Q), followed by one integer speed per machine. Job j takes ⌈p_j / s_i⌉ on machine i. |
| `machines unrelated M` | `M` unrelated machines (R), on which each job has its own processing time per machine. |

Each `M` is from 0 to 2147483647. Machine ids count up from 0 in the order of
the speeds. `machines single` and `machines identical 1` are different
instances, since solvers may check for one machine.

## Objective

`objective NAME` names the objective to minimise, in the γ field of the α|β|γ
notation:

| Name | Objective |
|---|---|
| `cmax` | The makespan, max C_j. |
| `lmax` | The largest lateness, max (C_j − d_j). |
| `sum-wc` | The weighted completion, Σ w_j·C_j. |
| `sum-u` | The number of late jobs, those with C_j > d_j. |
| `sum-wu` | The total weight of the late jobs. |
| `sum-wt` | The weighted tardiness, Σ w_j·max(0, C_j − d_j). |
| `fmax` | The largest job cost, max f_j(C_j). |

## Preemption

`preemption yes` lets a job be split into several pieces, and `preemption no`
does not.

## Jobs

```text
job <id> <release date> <weight> <processing time>*
```

The ids count up from 0 in file order. A job has one processing time, or on
unrelated machines exactly one per machine, in machine id order. A job starts
no earlier than its release date. The weight scales its contribution to the
weighted objectives and its weighted lateness under fmax.

## Due dates

```text
due <job> <due date>
```

A job has at most one due date, and a job without one has none. The objectives
`lmax`, `sum-u`, `sum-wu` and `sum-wt` need a due date for every job, and `fmax`
needs one for every job without a step table.

## Step tables

```text
steps <job> <count> (<time> <cost>)*
```

Under fmax, a step table replaces the job's weighted lateness w_j·(C_j − d_j)
as its cost. The table has `count` breakpoints, each a time and a cost. The job
costs the cost of the last breakpoint whose time is at most its completion, or
the first cost when it completes before the first time. A job has at most one
step table.

## Precedences

```text
precedence <before> <after>
```

`before` and `after` are job ids. The line means that `after` starts no earlier
than `before` completes.

## Values

Speeds, processing times, release dates, weights, due dates and the times and
costs of breakpoints are decimal integers that fit in a signed 64-bit integer,
with an optional sign. The layout allows any such value, and the instance
builder then refuses:

- a negative processing time, release date, weight or due date;
- a step table without breakpoints, with a negative first time, with times
  that do not increase strictly or with costs that decrease;
- a step table under an objective other than fmax;
- a machine environment without a machine, or a speed below 1;
- preemption on uniform or unrelated machines;
- a job without the due date that its objective needs;
- precedences that form a cycle, including a job that precedes itself;
- release dates and durations that could add up to 2^63 − 1, and weights, due
  dates or costs that could make an objective value reach it.

The reader reports a refused job, due date or step table at the line of its
record, and a refusal of the instance as a whole without a line.

## Grammar

The grammar uses EBNF. `blank` is one or more spaces or tabs. Blank lines and
comments may come before any `line`. Each job `id` must equal the number of
jobs before it, every other job id must be below the number of jobs, and the
counts must match the header. The number of speeds and of processing times per
job follow from the machines line.

```ebnf
file        = header, machines, objective, preemption,
              { job }, { due }, { steps }, { precedence } ;
header      = "machine-scheduling", 4 * ( blank, count ), eol ;
machines    = "machines", blank,
              ( "single"
              | "identical", blank, count
              | "uniform", blank, count, { blank, integer }
              | "unrelated", blank, count ), eol ;
objective   = "objective", blank,
              ( "cmax" | "lmax" | "sum-wc" | "sum-u" | "sum-wu" | "sum-wt"
              | "fmax" ), eol ;
preemption  = "preemption", blank, ( "yes" | "no" ), eol ;
job         = "job", blank, id, blank, integer, blank, integer,
              { blank, integer }, eol ;
due         = "due", blank, id, blank, integer, eol ;
steps       = "steps", blank, id, blank, count,
              { blank, integer, blank, integer }, eol ;
precedence  = "precedence", blank, id, blank, id, eol ;

count       = digits ;
id          = digits ;
integer     = [ "+" | "-" ], digits ;
digits      = digit, { digit } ;
eol         = [ blank ], [ CR ], LF ;
```

## Writing

The writer puts one record per line with single spaces between tokens, and
writes integers without a sign unless they are negative. It writes every job's
release date and weight, including the defaults 0 and 1, and writes the due
dates and step tables in job order. It writes no comments or blank lines.

## Compressed files

The format has no compression of its own. `campion-runner` decompresses gzip and
other files before the reader sees them.
