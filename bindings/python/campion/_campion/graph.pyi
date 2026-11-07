from typing import Final, Never, final

import numpy as np
import numpy.typing as npt

INF: Final[int]

@final
class Graph:
    def __init__(self, node_count: int, sources: npt.ArrayLike, targets: npt.ArrayLike) -> None: ...
    @property
    def node_count(self) -> int: ...
    @property
    def edge_count(self) -> int: ...

@final
class Forest:
    def __init__(self, cannot_be_constructed: Never, /) -> None: ...
    @property
    def edges(self) -> npt.NDArray[np.int64]: ...
    @property
    def weight(self) -> int | float: ...

def minimum_spanning_forest(graph: Graph, weights: npt.NDArray[np.int64] | npt.NDArray[np.float64]) -> Forest: ...
