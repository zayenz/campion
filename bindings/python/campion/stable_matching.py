"""Stable matchings under preferences: stable marriage, hospitals/residents and
stable roommates.

Build a `TwoSided` instance from each proposer's list of receivers and each
receiver's list of proposers, with an optional capacity per receiver and
optional weights, or a `Roommates` instance from each agent's list of other
agents. `read` reads either kind from a file in Campion's stable matching
format. Agents have dense ids from zero on each side, one less than in a file.
Lists rank agents best first, may be incomplete, and must be mutual: an agent
lists another exactly when that one lists it back.

Weights have one row per agent, with one weight per entry of its list, and both
roommates of a pair must give it the same weight. Instances never change once
built, and the builders raise `ValueError` for anything that the model refuses:
an unknown or repeated id, asymmetric acceptability, a roommate that lists
itself, capacities or weights of the wrong shape, a capacity of zero, or an
integer out of range.

A matching is a read-only NumPy `int64` array with one partner per agent, a
proposer's receiver or a roommate's roommate, and -1 for an unmatched agent.

These are preview algorithms, so their API may still change.
"""

from os import PathLike
from pathlib import Path
from typing import Literal, TypeAlias

import numpy as np
import numpy.typing as npt

from ._campion import stable_matching as _native

TwoSided = _native.TwoSided
Roommates = _native.Roommates
StablePartition = _native.StablePartition
OptimalMatching = _native.OptimalMatching

Objective: TypeAlias = Literal["egalitarian", "weight"]

__all__ = [
    "Objective",
    "OptimalMatching",
    "Roommates",
    "StablePartition",
    "TwoSided",
    "gale_shapley",
    "irving",
    "optimal",
    "read",
]


def read(path: str | PathLike[str]) -> TwoSided | Roommates:
    """Returns the instance in the file at `path`, in Campion's stable matching
    format: a `TwoSided` instance for a `marriage` or `hospitals` file and a
    `Roommates` instance for a `roommates` file, with weights if the file has
    them.

    The file is read as it is, so unlike the command line it may not be
    compressed. Raises `ValueError` for a file that breaks the format or that
    the model refuses, with the line at fault, and `OSError` if it cannot be
    read.
    """
    return _native.read(Path(path).read_bytes())


def gale_shapley(instance: TwoSided) -> npt.NDArray[np.int64]:
    """Returns the proposer-optimal stable matching of `instance`, from preview
    Gale-Shapley, as each proposer's receiver, or -1.

    It gives every proposer the best receiver it has in any stable matching, and
    a receiver takes up to its capacity of proposers. Weights are ignored.
    """
    return _native.gale_shapley(instance)


def irving(instance: Roommates) -> npt.NDArray[np.int64] | StablePartition:
    """Returns a stable matching of `instance`, as each agent's roommate, or -1,
    or a `StablePartition` that proves that none exists, from preview stable
    roommates by Irving's algorithm.

    `StablePartition.parties` lists each party's agents in cyclic order, each
    agent followed by the first agent of its remaining list. At least one party
    is odd, with three or more agents, and the others are pairs. Parties start
    at their lowest id and come in order of it, and agents in no party are
    alone. Weights are ignored.
    """
    return _native.irving(instance)


def optimal(instance: TwoSided, objective: Objective = "egalitarian") -> OptimalMatching:
    """Returns a stable marriage of least cost, from preview optimal stable
    marriage over the rotation poset.

    With `"egalitarian"` a matching costs the sum of every matched agent's rank
    of its partner, counting from one, and with `"weight"` the total weight of
    its pairs. `OptimalMatching.receivers` holds each proposer's receiver, or
    -1, and `cost` the matching's cost, an `int`. Python has no checker for the
    certificate, so to check a result, use the Rust one.

    Raises `ValueError` if a receiver has a capacity above one, for `"weight"`
    on an instance without weights, if the magnitudes of the pair costs sum to
    more than 2**60 - 1, or for an unknown objective.
    """
    return _native.optimal(instance, objective)
