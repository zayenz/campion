#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# dependencies = ["h5py==3.15.1", "numpy==2.3.5"]
# ///
"""Writes tiny.h5 and tiny-latest.h5, one small OpenGM model in two versions of HDF5.

The layout is the one that OpenGM's `opengm::hdf5::save` writes, which formats/opengm.md
describes. src/formats/opengm/tests.rs repeats the numbers and energies by hand.

tiny.h5 has the oldest HDF5 structures, which the public OpenGM files use, and doubles.
tiny-latest.h5 has the newest ones, and floats. A group of more than eight objects would
get an index there that the reader refuses, so that file has one function type fewer: it
stores the Potts function as a table.
"""

import math
from pathlib import Path

import h5py
import numpy as np

STATES = [2, 3, 4]

EXPLICIT = 16000
ABSOLUTE_DIFFERENCE = 16002
TRUNCATED_ABSOLUTE_DIFFERENCE = 16003
SQUARED_DIFFERENCE = 16004
TRUNCATED_SQUARED_DIFFERENCE = 16005
POTTS = 16006

# The shape and the values of each function. The first variable of a table changes fastest.
FUNCTIONS: dict[int, list[tuple[list[int], list[float]]]] = {
    EXPLICIT: [
        ([], [0.5]),
        ([2], [0.25, -1.5]),
        ([3], [1.0, 0.5, 0.75]),
        ([4], [0.0, 1.25, 0.5, 2.0]),
        ([2, 3], [3.0, 0.5, 0.125, 2.5, math.inf, 1.0]),
    ],
    # OpenGM lists every type that its writer was compiled for. This is a sparse table.
    16001: [],
    ABSOLUTE_DIFFERENCE: [([2, 4], [0.5])],
    TRUNCATED_ABSOLUTE_DIFFERENCE: [([3, 4], [2.0, 0.75])],
    SQUARED_DIFFERENCE: [([3, 4], [0.25])],
    TRUNCATED_SQUARED_DIFFERENCE: [([3, 4], [3.0, 0.5])],
    POTTS: [([2, 3], [-0.25, 0.625])],
}

# The type, the index within the type, and the variables of each factor. Two share a function.
FACTORS: list[tuple[int, int, list[int]]] = [
    (EXPLICIT, 0, []),
    (EXPLICIT, 1, [0]),
    (EXPLICIT, 2, [1]),
    (EXPLICIT, 3, [2]),
    (EXPLICIT, 4, [0, 1]),
    (ABSOLUTE_DIFFERENCE, 0, [0, 2]),
    (ABSOLUTE_DIFFERENCE, 0, [0, 2]),
    (TRUNCATED_ABSOLUTE_DIFFERENCE, 0, [1, 2]),
    (SQUARED_DIFFERENCE, 0, [1, 2]),
    (TRUNCATED_SQUARED_DIFFERENCE, 0, [1, 2]),
    (POTTS, 0, [0, 1]),
]

# OpenGM's numbers for the type of the values.
FLOAT_VALUES = 0
DOUBLE_VALUES = 1


def write(group: h5py.Group, name: str, numbers: list[int] | list[float], dtype: str) -> None:
    dataset = group.create_dataset(name, data=np.array(numbers, dtype=dtype))
    dataset.attrs.create("reverse-shape", 1, dtype="u1")


def write_model(
    file: h5py.File,
    functions_of: dict[int, list[tuple[list[int], list[float]]]],
    model_factors: list[tuple[int, int, list[int]]],
    value_type: int,
) -> None:
    types = list(functions_of)
    header = [2, 0, len(STATES), len(model_factors), len(types)]
    for kind, functions in functions_of.items():
        header += [kind, len(functions)]
    header.append(value_type)

    factors: list[int] = []
    for kind, index, scope in model_factors:
        factors += [index, types.index(kind), len(scope), *scope]

    model = file.create_group("gm")
    write(model, "header", header, "<u8")
    write(model, "numbers-of-states", STATES, "<u8")
    for kind, functions in functions_of.items():
        if not functions:
            continue
        indices: list[int] = []
        values: list[float] = []
        for shape, function_values in functions:
            indices += [len(shape), *shape] if kind == EXPLICIT else shape
            values += function_values
        group = model.create_group(f"function-id-{kind}")
        write(group, "indices", indices, "<u8")
        write(group, "values", values, "<f4" if value_type == FLOAT_VALUES else "<f8")
    write(model, "factors", factors, "<u8")


def main() -> None:
    directory = Path(__file__).parent
    with h5py.File(directory / "tiny.h5", "w", libver="earliest") as file:
        write_model(file, FUNCTIONS, FACTORS, DOUBLE_VALUES)

    [(potts_shape, [equal, different])] = FUNCTIONS[POTTS]
    potts_table = [
        equal if first == second else different for second in range(potts_shape[1]) for first in range(potts_shape[0])
    ]
    functions = {kind: list(functions) for kind, functions in FUNCTIONS.items() if kind != POTTS}
    functions[EXPLICIT].append((potts_shape, potts_table))
    potts_index = len(functions[EXPLICIT]) - 1
    factors = [(EXPLICIT, potts_index, scope) if kind == POTTS else (kind, index, scope) for kind, index, scope in FACTORS]
    with h5py.File(directory / "tiny-latest.h5", "w", libver="latest") as file:
        write_model(file, functions, factors, FLOAT_VALUES)


if __name__ == "__main__":
    main()
