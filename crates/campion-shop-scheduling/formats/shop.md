# The native shop-scheduling format

This is Campion's text format for flow-, job- and open-shop instances.
`shop.iris` beside this file is the reader spec for its layout.
`campion_shop_scheduling::formats::shop` reads and writes it.

The format holds everything an `Instance` holds: the shop type, the number of
machines, and each job's visits to machines with their processing times.
Generated benchmark instances are written in it, so the writer's output is part
of the format: the same instance always writes the same bytes.

## Example

```text
# Two jobs on three machines. The first job skips machine 1.
shop-scheduling 2 3
shop job
job 0 2 2 4 0 3
job 1 3 1 2 0 5 2 1
```

## Lines

A file is UTF-8 text. LF ends a line, and CR before the LF is ignored. The last
LF is optional.

Line order is fixed: the header, the shop line, then the jobs. Every record is
one line. The reader also accepts a job record that continues over several
lines and several job records on one line, but the writer never writes either.

Blank lines may appear anywhere. A line whose first character after any spaces,
tabs or CRs is `#` is a comment. There are no trailing comments. Tokens on a line
are separated by spaces or tabs. Keywords are lower case.

Nothing may follow the last job except blank lines and comments.

## Header

`shop-scheduling J M` gives the number of jobs and the number of machines. Each
count is from 0 to 2147483647, and the file must hold exactly `J` job records.
Machine ids count up from 0.

## Shop

| Line | Shop |
|---|---|
| `shop flow` | A flow shop (F): every job visits machines 0 to M − 1 once each, in that order. |
| `shop job` | A job shop (J): each job visits its machines in the order of its record. |
| `shop open` | An open shop (O): each job visits its machines in an order that the solution chooses. The order of the record means nothing. |

## Jobs

```text
job <id> <count> (<machine> <processing time>)*
```

The ids count up from 0 in file order. `count` is the number of visits, from 0
to 2147483647, and the record holds that many pairs of a machine and a
processing time. In a flow or job shop the pairs are the job's route, in order.
A job visits each machine at most once in every shop type, and a job-shop or
open-shop job visits at least one machine.

## Values

Machines are ids below `M`. Processing times are decimal integers that fit in a
signed 64-bit integer, with an optional sign. The layout allows any such time,
and the instance builder then refuses:

- an instance without machines;
- a negative processing time;
- a job that visits a machine twice;
- a job-shop or open-shop job without visits;
- a flow-shop job that does not visit machines 0 to M − 1 in that order;
- processing times whose sum reaches 2^63 − 1.

The reader reports a refused job at the line of its record, and a refusal of
the instance as a whole without a line.

## Grammar

The grammar uses EBNF. `blank` is one or more spaces or tabs. Blank lines and
comments may come before any `line`. Each job `id` must equal the number of
jobs before it, each `machine` must be below the number of machines, the number
of jobs must match the header, and the number of pairs in a job must match its
`count`.

```ebnf
file        = header, shop, { job } ;
header      = "shop-scheduling", blank, count, blank, count, eol ;
shop        = "shop", blank, ( "flow" | "job" | "open" ), eol ;
job         = "job", blank, id, blank, count,
              { blank, machine, blank, integer }, eol ;

count       = digits ;
id          = digits ;
machine     = digits ;
integer     = [ "+" | "-" ], digits ;
digits      = digit, { digit } ;
eol         = [ blank ], [ CR ], LF ;
```

## Writing

The writer puts one record per line with single spaces between tokens, and
writes integers without a sign. It writes the jobs in id order, each with its
visits in operation id order, and writes no comments or blank lines.

## Compressed files

The format has no compression of its own. `campion-runner` decompresses gzip and
other files before the reader sees them.
