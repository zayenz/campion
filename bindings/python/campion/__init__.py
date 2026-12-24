"""Combinatorial algorithms, models, proofs, inference, optimisation and networks."""

from importlib.metadata import version as _distribution_version

from . import (
    clique,
    clustering,
    flow,
    graph,
    machine_scheduling,
    network,
    path_search,
    pbqp,
    project_scheduling,
    shop_scheduling,
    stable_matching,
)
from ._campion import Cancellation, version

__version__ = _distribution_version("campion")

__all__ = [
    "Cancellation",
    "__version__",
    "clique",
    "clustering",
    "flow",
    "graph",
    "machine_scheduling",
    "network",
    "path_search",
    "pbqp",
    "project_scheduling",
    "shop_scheduling",
    "stable_matching",
    "version",
]
