from typing import Never, TypeAlias, final

import numpy as np
import numpy.typing as npt

from .graph import Digraph, Graph

_Costs: TypeAlias = npt.NDArray[np.int64] | npt.NDArray[np.float64]
_Amounts: TypeAlias = npt.NDArray[np.int64]

@final
class OptimalFlow:
    def __init__(self, cannot_be_constructed: Never, /) -> None: ...
    @property
    def flows(self) -> npt.NDArray[np.int64]: ...
    @property
    def potentials(self) -> _Costs: ...
    @property
    def cost(self) -> int | float: ...

@final
class InfeasibleCut:
    def __init__(self, cannot_be_constructed: Never, /) -> None: ...
    @property
    def inside(self) -> npt.NDArray[np.bool_]: ...

@final
class UnboundedCycle:
    def __init__(self, cannot_be_constructed: Never, /) -> None: ...
    @property
    def flows(self) -> npt.NDArray[np.int64]: ...
    @property
    def cycle(self) -> npt.NDArray[np.int64]: ...

@final
class Tour:
    def __init__(self, cannot_be_constructed: Never, /) -> None: ...
    @property
    def walk(self) -> npt.NDArray[np.int64]: ...
    @property
    def weight(self) -> int: ...

@final
class ClosedSet:
    def __init__(self, cannot_be_constructed: Never, /) -> None: ...
    @property
    def inside(self) -> npt.NDArray[np.bool_]: ...

@final
class BipartiteSolution:
    def __init__(self, cannot_be_constructed: Never, /) -> None: ...
    @property
    def solution(self) -> npt.NDArray[np.int64]: ...
    @property
    def cost(self) -> int | float: ...
    @property
    def flow(self) -> OptimalFlow: ...

@final
class SspWorkspace:
    def __init__(self) -> None: ...
    def solve(
        self,
        graph: Digraph,
        supplies: _Amounts,
        capacities: _Amounts,
        costs: _Costs,
        lower_bounds: _Amounts | None = None,
        *,
        warm: bool,
    ) -> OptimalFlow | InfeasibleCut | UnboundedCycle: ...
    def set_potentials(self, potentials: _Costs) -> None: ...

def ssp(
    graph: Digraph, supplies: _Amounts, capacities: _Amounts, costs: _Costs, lower_bounds: _Amounts | None = None
) -> OptimalFlow | InfeasibleCut | UnboundedCycle: ...
def network_simplex(
    graph: Digraph,
    supplies: _Amounts,
    capacities: _Amounts,
    costs: npt.NDArray[np.int64],
    lower_bounds: _Amounts | None = None,
) -> OptimalFlow | InfeasibleCut | UnboundedCycle: ...
def chinese_postman(graph: Graph | Digraph, weights: npt.NDArray[np.int64]) -> Tour | ClosedSet: ...
def transportation(
    supplies: _Amounts, demands: _Amounts, rows: npt.ArrayLike, columns: npt.ArrayLike, costs: _Costs
) -> BipartiteSolution | InfeasibleCut: ...
def b_matching(
    row_degrees: _Amounts, column_degrees: _Amounts, rows: npt.ArrayLike, columns: npt.ArrayLike, costs: _Costs
) -> BipartiteSolution | InfeasibleCut: ...
def semi_assignment(
    row_count: int,
    lower_quotas: _Amounts,
    upper_quotas: _Amounts,
    rows: npt.ArrayLike,
    columns: npt.ArrayLike,
    costs: _Costs,
) -> BipartiteSolution | InfeasibleCut: ...
