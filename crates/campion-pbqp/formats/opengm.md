# OpenGM HDF5 models (`.h5`)

Campion reads the HDF5 files that [OpenGM](https://github.com/opengm/opengm)
writes, if every factor has at most two variables. The OpenGM benchmark of
Kappes et al. uses this format. There is no writer: `campion pbqp convert`
turns a model into `.pbqp`, `.cfn` or `.opb`, and into `.wcsp` if `.wcsp` can
hold its costs.

| Interface | Reader |
|---|---|
| Command line | `campion pbqp solve model.h5`, `campion pbqp convert model.h5 model.cfn` |
| Rust | `campion_pbqp::formats::opengm::read`, `read_with_digits` |
| Python | `campion.pbqp.read_opengm(path, dtype)` |
| C++ | `campion::pbqp::Float64Graph::read_opengm(bytes)`, `Int64Graph::read_opengm(bytes)` |

The command line knows the format by the extension `.h5`. It also reads
`.h5.gz`, `.h5.xz` and `.h5.zst`, because it decompresses an instance before it
looks at the format. The Rust, Python and C++ readers take the file as it is,
so decompress it first.

The reader is Campion's own and needs no HDF5 library. It reads the part of HDF5
that [HDF5 structures](#hdf5-structures) lists.

## Layout

The layout is that of version 2.0, which `opengm::hdf5::save` writes. This
description follows the
[OpenGM source at commit `decdacf`](https://github.com/opengm/opengm/tree/decdacf4caad223b0ab5478d38a855f8767a394f/include/opengm):
`graphicalmodel/graphicalmodel_hdf5.hxx` for the datasets, and the
`FunctionSerialization` of each file in `functions/`.

The file has one group at its root, which may have any name; the public files
call it `gm`. Every dataset has one dimension. All but `values` hold unsigned
integers.

| Dataset | Contents |
|---|---|
| `header` | `2, 0`, the counts of variables, factors and function types, then a number and a function count for each type, then the type of the values. Files from before the last entry existed leave it out |
| `numbers-of-states` | The number of options of each variable |
| `factors` | For each factor: the function's index within its type, the type's position in the header's list, the number of variables, and the variables |
| `function-id-N/indices` | The shapes of the functions of type `N`, one after another |
| `function-id-N/values` | Their values: `float`, `double`, or 64-bit integers |

Variable `i` becomes node `i`. A factor without variables is a constant. As in
the UAI reader, constants join every option of node 0, unary factors add up in
their node, and several factors on one pair become parallel edges. Functions
that factors share stay shared.

## HDF5 structures

OpenGM stores its datasets in one plain way, so the reader supports little more
than that. The structures are those of the
[HDF5 file format specification](https://support.hdfgroup.org/documentation/hdf5/latest/_f_m_t3.html).

| Structure | Supported | Refused |
|---|---|---|
| Superblock | Versions 0, 2 and 3, with 8-byte addresses and lengths | Version 1, other sizes, a user block |
| Object header | Versions 1 and 2, with continuations | Shared messages |
| Group | A symbol table, or link messages in the header | Dense link storage, soft and external links |
| Dataset | One dimension, contiguous in the file, or empty | Other ranks; compact, chunked, virtual or filtered data; data in external files |
| Number | Little-endian 64-bit integers, signed or unsigned, and IEEE 754 floats of 32 or 64 bits | Every other type, byte order and size |

Files from HDF5 1.10 with its default settings have the old form of each
structure, and files from HDF5 2.x with its defaults have the new one. The new
form gives a group of more than eight objects dense link storage. An OpenGM
model gets there with six function types in use.

`h5repack` from the HDF5 tools rewrites a refused file in a form that the reader
supports. It undoes dense link storage, chunks and compression:

```sh
h5repack -c 100 -l CONTI -f NONE model.h5 repacked.h5
```

This was tried with HDF5 2.3.1.

## Functions

| Type | Function | Shape in `indices` | `values` | Energy of options `a` and `b` |
|---|---|---|---|---|
| 16000 | Explicit | The number of variables, then each size | One per entry, the first variable changing fastest | The entry |
| 16002 | Absolute difference | Both sizes | `w` | `w·abs(a − b)` |
| 16003 | Truncated absolute difference | Both sizes | `t`, `w` | `w·min(abs(a − b), t)` |
| 16004 | Squared difference | Both sizes | `w` | `w·(a − b)²` |
| 16005 | Truncated squared difference | Both sizes | `t`, `w` | `w·min((a − b)², t)` |
| 16006 | Potts | Both sizes | `e`, `d` | `e` if `a = b`, otherwise `d` |

A header may list other types that no function uses, since OpenGM lists every
type that the writing program was compiled for.

## Costs

The energies add up, and the solver minimises them. A file does not record
whether its model adds or multiplies, or minimises or maximises, so a model
meant otherwise reads as a different problem.

- An `f64` target keeps each energy, with zero digits.
- An `i64` or `i128` target multiplies each energy by 10 to the power of
  `digits`, rounds it to the nearest integer, and records `digits` on the
  instance. The default is 6. The command line, Python and C++ always use it,
  and `read_with_digits` takes 0 to 18. This is the rule of the UAI reader.
  Each energy rounds on its own, so the total of an assignment can differ from
  its rounded energy by half a unit per factor. An exact result is exact for
  the rounded costs.
- An energy of `+inf` forbids its options.
- 64-bit integer values are read as the nearest `f64`, so an integer beyond
  2^53 can change.

Python and C++ do not expose the digits: an `int64` cost counts millionths.

## Refused files

| Error | Reason |
|---|---|
| `NonPairwise` | A factor has three or more variables |
| `UnsupportedFunctionType` | A function has a type outside the table above, such as a sparse table or a learnable function |
| `InvalidCost` | An energy is NaN or `-inf` |
| `CostOutOfRange` | An energy does not fit the target at its digits. A smaller `digits` or `i128` may hold it |
| `Build` | The model refuses the instance, for example a factor with the same variable twice |
| `UnsupportedHdf5Feature` | The file uses a part of HDF5 that the reader does not support, which the error names |
| `Layout` | The file is not HDF5 or is damaged, or a count, index or shape does not fit the rest |

Every address and size is checked against the file before it is used, so a
damaged file ends in an error. A domain or a table from a closed form may not
have more than 2^24 costs, as in the other readers, and all domains and closed
forms of a file together may not have more than 2^28, which is 2 GiB of 8-byte
costs. Functions that factors share count once. The reader ignores HDF5's
checksums, so it does not notice a changed number.
