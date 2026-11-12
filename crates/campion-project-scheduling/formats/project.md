# The native project format

This is Campion's text format for project scheduling instances. `project.iris`
beside this file is the reader spec for its layout.
`campion_project_scheduling::formats::project` reads and writes it.

The format holds everything a `Project` holds: activity durations, generalised
precedences, renewable resources with the activities' demands, and an optional
deadline. Generated benchmark instances are written in it, so the writer's
output is part of the format: the same project always writes the same bytes.

## Example

```text
# Two activities on one machine. The second starts at least 3 and at most 4
# after the first starts.
project 2 1 2
deadline none
resource 0 1
activity 0 3 1
activity 1 2 1
precedence 0 1 3
precedence 1 0 -4
```

## Lines

A file is UTF-8 text. LF ends a line, and CR before the LF is ignored. The last
LF is optional.

Line order is fixed: the header, the deadline line, then the resources, the
activities and the precedences. Every record is one line. The reader also
accepts an activity record that continues over several lines, but the writer
never writes one.

Blank lines may appear anywhere. A line whose first character after any spaces,
tabs or CRs is `#` is a comment. There are no trailing comments. Tokens on a line
are separated by spaces or tabs. Keywords are lower case.

Nothing may follow the last precedence except blank lines and comments.

## Header

`project A R P` gives the number of activities, resources and precedences. Each
count is from 0 to 2147483647, and the file must hold exactly that many records
of each kind.

## Deadline

`deadline none` means the project has no deadline. `deadline D` requires every
activity to finish by time `D`.

## Resources

```text
resource <id> <capacity>
```

The ids count up from 0 in file order. The capacity is how much of the
resource is available at any time.

## Activities

```text
activity <id> <duration> <demand>*
```

The ids count up from 0 in file order. An activity has exactly one demand per
resource, in resource id order: how much of that resource it holds while it
runs. A demand of 0 means the activity does not use the resource.

## Precedences

```text
precedence <from> <to> <lag>
```

`from` and `to` are activity ids. The line means that `to` starts at least `lag`
after `from` starts, for a lag of either sign. A plain finish-to-start
precedence from an activity of duration p has lag p. A maximum lag d from `i`
to `j`, meaning that `j` starts at most `d` after `i` starts, is written as the
precedence from `j` to `i` with lag `-d`. Precedence ids count up from 0 in file
order.

## Values

Durations, capacities, demands, lags and the deadline are decimal integers that
fit in a signed 64-bit integer, with an optional sign. The layout allows any
such value, and the project builder then refuses:

- a negative duration, capacity, demand or deadline;
- a demand above the capacity of its resource;
- a precedence from an activity to itself;
- durations and lag magnitudes whose sum reaches 2^63 − 1, and demands on one
  resource whose sum does.

The reader reports a refused value at the line of its record, and a refused sum
without a line.

## Grammar

The grammar uses EBNF. `blank` is one or more spaces or tabs. Blank lines and
comments may come before any `line`. Each `id` must equal the number of records
of its kind before it, and the counts must match the header.

```ebnf
file       = header, deadline, { resource }, { activity }, { precedence } ;
header     = "project", blank, count, blank, count, blank, count, eol ;
deadline   = "deadline", blank, ( "none" | integer ), eol ;
resource   = "resource", blank, id, blank, integer, eol ;
activity   = "activity", blank, id, blank, integer, { blank, integer }, eol ;
precedence = "precedence", blank, id, blank, id, blank, integer, eol ;

count      = digits ;
id         = digits ;
integer    = [ "+" | "-" ], digits ;
digits     = digit, { digit } ;
eol        = [ blank ], [ CR ], LF ;
```

## Writing

The writer puts one record per line with single spaces between tokens, writes
every demand including zeros, and writes integers without a sign unless they
are negative. It writes no comments or blank lines.

## Compressed files

The format has no compression of its own. `campion-runner` decompresses gzip and
other files before the reader sees them.
