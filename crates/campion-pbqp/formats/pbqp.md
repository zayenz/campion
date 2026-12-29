# The native `.pbqp` format

This is Campion's text format for PBQP instances, version 1. `pbqp.iris` beside
this file is the reader spec for its layout. `campion_pbqp::formats::pbqp` reads
and writes it.

## Example

```text
pbqp 1
# Two nodes, one shared matrix.
cost decimal 2
nodes 2
matrices 1
edges 2
node 0 "t1" 1.00 inf "a" "b"
node 1 0.50 -0.25
matrix M 2 2
0.00 1.00
inf 0.00
edge 0 1 M
edge 1 0 inline 1.00 2.00 3.00 4.00
```

## Lines

A file is UTF-8 text. LF ends a line, and CR before the LF is ignored. The last
LF is optional.

Every record is one line, and line order is fixed: the version, the cost line,
the three counts, then the nodes, the matrices and the edges.

Blank lines may appear anywhere. A line whose first character after any spaces,
tabs or CRs is `#` is a comment. There are no trailing comments, so a `#` later
in a line is part of that line. Tokens on a line are separated by spaces or
tabs. Keywords are lower case.

Nothing may follow the last edge except blank lines and comments.

## Header

`pbqp 1` gives the format version.

The cost line says how costs are written:

| Line | Costs |
|---|---|
| `cost int` | Integers, such as `-3` |
| `cost decimal D` | Decimals with at most `D` fraction digits, such as `1.25`. `D` is from 0 to 18. |
| `cost float` | Floating-point numbers, such as `1.5e-3` |
| `cost lex W` | Lexicographic costs of `W` integer components, such as `0,-3,1`. `W` is from 1 to 64. |

`nodes N`, `matrices M` and `edges E` give the number of records of each kind.
Each count is at most 2147483647. The file must hold exactly that many.

## Costs

`inf` is an infinite cost, which forbids a choice, under every cost line. There
is no other spelling of infinity, and `-inf` and `nan` are errors.

A finite cost must match the grammar of the cost line. Costs may be negative.

### Lexicographic costs

Under `cost lex W`, a finite cost is one token of exactly `W` integers separated
by commas, with no spaces, such as `0,-3,1`. Each component is an `i64`, and
the first is the most important: one cost is below another when it is lower at
the first component where the two differ. A first component of
9223372036854775807, `i64::MAX`, would be infinite, so it is an error, and `inf`
is the only infinite cost.

```text
pbqp 1
cost lex 2
nodes 2
matrices 0
edges 1
node 0 0,5 1,-2
node 1 0,0 inf
edge 0 1 inline 0,0 0,1 2,0 0,0
```

## Nodes

```text
node <id> [label] cost+ [option-label+]
```

The ids count up from zero in file order. The costs give the options of the
node, so a node has at least one cost.

Labels are quoted and costs are not. A label before the costs labels the node,
and labels after the costs label the options. A node has no option labels, or
one per option.

## Matrices

```text
matrix <name> <rows> <cols>
```

This line is followed by `rows` lines of `cols` costs each. Rows and columns are
at least 1. A name is any token other than `inline`, and names are unique. A
matrix that no edge uses is allowed.

## Edges

```text
edge <first> <second> <name>
edge <first> <second> inline cost+
```

`first` and `second` are different node ids, in either order. Rows of the matrix
are options of `first`, and columns are options of `second`, and the matrix must
have that shape.

The first form uses a matrix defined above. The second gives the costs in
row-major order, and the endpoints give the shape. Two edges may join the same
nodes, and they stay separate edges.

## Labels

A label is written between double quotes. A label may be empty, and it has no
spaces in the file. Each of these ASCII characters must be written as `\HH`,
a backslash and two hexadecimal digits of the character's code:

- codes `00` to `20`, which include space and the line endings
- code `7F`
- `"` (`22`) and `\` (`5C`)

All other text, including non-ASCII text, is written as it is. An escape may
give any code from `00` to `7F`, in upper or lower case. For example, `"a b"` is
written `"a\20b"`.

## Grammar

The grammar uses EBNF. `blank` is one or more spaces or tabs. Blank lines and
comments may come before any `line`.

```ebnf
file      = version, cost line, counts, { node }, { matrix }, { edge } ;
version   = "pbqp", blank, "1", eol ;
cost line = "cost", blank, ( "int" | "decimal", blank, digits | "float"
            | "lex", blank, digits ), eol ;
counts    = "nodes", blank, digits, eol,
            "matrices", blank, digits, eol,
            "edges", blank, digits, eol ;

node      = "node", blank, digits, [ blank, label ], costs,
            { blank, label }, eol ;
matrix    = "matrix", blank, name, blank, digits, blank, digits, eol,
            row, { row } ;
row       = cost, { blank, cost }, eol ;
edge      = "edge", blank, digits, blank, digits, blank,
            ( name | "inline", costs ), eol ;
costs     = blank, cost, { blank, cost } ;

cost      = "inf" | exact | float | lex ;
exact     = [ sign ], digits, [ ".", digits ] ;
float     = [ sign ], ( digits, [ ".", [ digits ] ] | ".", digits ),
            [ ( "e" | "E" ), [ sign ], digits ] ;
lex       = integer, { ",", integer } ;
integer   = [ sign ], digits ;
sign      = "+" | "-" ;
digits    = digit, { digit } ;
label     = '"', { label char | "\", hex, hex }, '"' ;
name      = ? a token other than "inline" ? ;
label char = ? a character that needs no escape ? ;
eol       = [ blank ], [ CR ], LF ;
```

`exact` applies under `cost int` and `cost decimal`, `float` applies under
`cost float`, and `lex`, with exactly `W` integers, under `cost lex W`. `cost int` allows no fraction, and `cost decimal D` allows at most
`D` fraction digits.

## Reading into a cost type

An `f64` reader keeps the values of the file.

An `i64` reader stores each cost as an integer, scaled by 10 to the power of a
digit count, and records the count on the instance. The caller may choose the
count, from 0 to 18. Otherwise it is 0 for `cost int`, and 6 for `cost float` and
for `cost decimal D`, whatever `D` is.

- Integer and decimal costs convert exactly. A cost that needs more fraction
  digits than the count allows is an error, and it is never rounded.
- Float costs round to the nearest integer.
- `inf` becomes the infinite cost, `i64::MAX`. A finite cost that would equal or
  pass `i64::MAX` is an error.

The count of a `cost decimal D` file does not follow `D`. A file written with
fewer than 6 digits keeps its values and moves to 6 digits. A file written with
more than 6 digits needs the caller to choose the count to read exactly, and
without that a cost that needs more than 6 fraction digits is an error.

A `Lex<K>` reader reads only `cost lex W` files with `W` at most `K`, and pads
each cost with zeros up to `K` components. A `HeapLex` reader reads every
`cost lex W` file, and its costs have `W` components. Their instances have no
digits. A scalar reader refuses a `cost lex` file, and a lexicographic reader a
scalar one, each with a typed error. The instance builder also refuses a lexicographic instance whose
components are too large: for each component, the sum over the node vectors
and edge matrices of each table's largest finite magnitude must be at most 2⁴⁷.

A writer picks the cost line from the instance: `cost int` for an `i64` instance
with no digits, `cost decimal D` for one with `D` digits, `cost float` for an
`f64` instance, and `cost lex W` for a `Lex<K>` instance, where `W` is the
smallest width, at least 1, that holds every finite cost's nonzero components.
The file therefore does not depend on `K`. For a `HeapLex` instance, `W` is the
width of its costs. A writer refuses an instance that needs a `W` above 64.

## Compressed files

The format has no compression of its own. `campion-runner` decompresses gzip and
other files before the reader sees them.
