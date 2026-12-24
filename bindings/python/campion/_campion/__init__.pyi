from typing import final

from . import clique as clique
from . import clustering as clustering
from . import flow as flow
from . import graph as graph
from . import machine_scheduling as machine_scheduling
from . import network as network
from . import path_search as path_search
from . import pbqp as pbqp
from . import project_scheduling as project_scheduling
from . import shop_scheduling as shop_scheduling
from . import stable_matching as stable_matching

@final
class Cancellation:
    def __init__(self) -> None: ...
    def cancel(self) -> None: ...
    def is_cancelled(self) -> bool: ...

def version() -> str: ...
