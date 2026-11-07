"""Combinatorial algorithms, models, proofs, inference, optimisation and networks."""

from importlib.metadata import version as _distribution_version

from . import graph, pbqp
from ._campion import version

__version__ = _distribution_version("campion")

__all__ = ["__version__", "graph", "pbqp", "version"]
