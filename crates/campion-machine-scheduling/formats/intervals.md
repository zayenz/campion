# The native fixed-interval format

This is Campion's text format for fixed-interval instances, the input of
activity selection and weighted interval scheduling. `intervals.iris` beside
this file is the reader spec for its layout.
`campion_machine_scheduling::formats::intervals` reads and writes it.

The format holds everything an `IntervalInstance` holds: each interval's start,
end and weight. Generated benchmark instances are written in it, so the
writer's output is part of the format: the same instance always writes the same
bytes.

## Example

```text
# Two intervals that share the time 3, and one after them.
intervals 3
interval 0 0 4 1
interval 1 3 6 2
interval 2 6 8 1
```

## Lines

A file is UTF-8 text. LF ends a line, and CR before the LF is ignored. The last
LF is optional.

The header comes first, then one record per interval. Every record is one line.
The reader also accepts a record that continues over several lines, but the
writer never writes one.

Blank lines may appear anywhere. A line whose first character after any spaces,
tabs or CRs is `#` is a comment. There are no trailing comments. Tokens on a line
are separated by spaces or tabs. Keywords are lower case.

Nothing may follow the last interval except blank lines and comments.

## Header

`intervals N` gives the number of intervals, from 0 to 2147483647, and the file
must hold exactly that many records.

## Intervals

```text
interval <id> <start> <end> <weight>
```

The ids count up from 0 in file order. An interval is half-open: it holds the
times t with start ≤ t < end. Two intervals that only share an endpoint, such
as `0 4` and `4 6`, are disjoint. The weight is the interval's value in a
selection; activity selection needs every weight to be 1.

## Values

Starts, ends and weights are decimal integers that fit in a signed 64-bit
integer, with an optional sign. The layout allows any such value, and the reader
then refuses:

- a negative start;
- an end no later than its start, which leaves the interval empty;
- a negative weight;
- weights that add up to more than 2^63 − 1.

The reader reports a refused interval at the line of its record, and weights too
large to add up without a line.

## Grammar

The grammar uses EBNF. `blank` is one or more spaces or tabs. Blank lines and
comments may come before any `line`. Each `id` must equal the number of
intervals before it, and the count must match the header.

```ebnf
file      = header, { interval } ;
header    = "intervals", blank, count, eol ;
interval  = "interval", blank, id, 3 * ( blank, integer ), eol ;

count     = digits ;
id        = digits ;
integer   = [ "+" | "-" ], digits ;
digits    = digit, { digit } ;
eol       = [ blank ], [ CR ], LF ;
```

## Writing

The writer puts one record per line with single spaces between tokens, and
writes integers without a sign. It writes every weight, and no comments or
blank lines.

## Compressed files

The format has no compression of its own. `campion-runner` decompresses gzip and
other files before the reader sees them.
