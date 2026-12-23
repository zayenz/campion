"""Times OR-tools' min-cost flow against Campion's successive shortest paths (SSP) and network
simplex on the same networks.

This is the external reference of the comparison in docs/algorithms/flow-ssp.md. For every
network of benchmarks/flow-ssp.toml and benchmarks/flow-network-simplex.toml, each once by
its checksum, it runs three solves a round, in an order that rotates between rounds:

- OR-tools' `SimpleMinCostFlow`, a cost-scaling push-relabel method, which the script loads
  outside the timer and times `solve()` alone with `perf_counter_ns`;
- `campion flow min-cost FILE --json --algorithm ssp`, whose `statistics.elapsed_seconds`
  is the solve alone, without reading the file;
- the same with `--algorithm network-simplex`.

Every run must find the same cost. OR-tools' `solve()` also builds its own graph and checks
feasibility with a maximum flow first, so it does more than Campion's timed solve.

Usage: python flow_reference.py CAMPION CAMPION_BENCH [--rounds N]. `just flow-reference`
runs it with the `crosscheck` dependency group. It materialises missing instances into
target/bench-cache with campion-bench, as crosscheck.py does.

It prints the load average at the start and end, and per network its name, the cost, and
each solver's median time in milliseconds with the fastest and slowest in brackets, then the
medians of the rounds' ratios of OR-tools' time to SSP's and to network simplex's, with the
least and greatest: below 1, OR-tools was faster.
"""

import argparse
import os
import statistics
import subprocess
import sys
import time
import tomllib
from collections.abc import Callable, Sequence
from pathlib import Path

from crosscheck import CACHE, FLOW_MANIFESTS, campion, cost, flow_network, ortools_solver

SOLVERS = ("or-tools", "ssp", "network-simplex")


def main() -> int:
    parser = argparse.ArgumentParser(description="Time OR-tools against Campion's min-cost flow solvers.")
    parser.add_argument("campion", help="the campion binary")
    parser.add_argument("bench", help="the campion-bench binary, which materialises missing instances")
    parser.add_argument("--rounds", type=int, default=11)
    args = parser.parse_args()

    print(f"load average at start: {load()}", flush=True)
    print("instance: cost; or-tools | ssp | network-simplex median [min, max] ms; or-tools/ssp, or-tools/ns [min, max]")
    for name, path in instances(args.bench):
        print(report(name, path, args.campion, args.rounds), flush=True)
    print(f"load average at end: {load()}")
    return 0


def instances(bench: str) -> list[tuple[str, Path]]:
    """Returns the name and cached file of every network of the flow manifests, in manifest
    order and each once by its checksum, after materialising missing files."""
    seen: dict[str, tuple[str, Path]] = {}
    for manifest in FLOW_MANIFESTS:
        entries = tomllib.loads(manifest.read_text())["instance"]
        paths = [CACHE / f"{entry['sha256']}-{entry['name']}" for entry in entries]
        if not all(path.exists() for path in paths):
            # campion-bench materialises instances only as it runs them.
            subprocess.run([bench, str(manifest)], check=True, stdout=subprocess.DEVNULL)
        for entry, path in zip(entries, paths, strict=True):
            seen.setdefault(entry["sha256"], (entry["name"], path))
    return list(seen.values())


def report(name: str, path: Path, binary: str, rounds: int) -> str:
    """Times the three solvers on one network for `rounds` rounds and returns its line."""
    runs: Sequence[Callable[[], tuple[int, float]]] = (
        lambda: ortools_run(path),
        lambda: campion_run(binary, path, "ssp"),
        lambda: campion_run(binary, path, "network-simplex"),
    )
    seconds: list[list[float]] = [[] for _ in SOLVERS]
    costs: set[int] = set()
    for round_index in range(rounds):
        for offset in range(len(SOLVERS)):
            index = (round_index + offset) % len(SOLVERS)
            found, elapsed = runs[index]()
            costs.add(found)
            seconds[index].append(elapsed)
    if len(costs) != 1:
        raise RuntimeError(f"{name}: the solvers disagree on the cost: {sorted(costs)}")
    ortools, ssp, simplex = seconds
    times = " | ".join(milliseconds(solver_seconds) for solver_seconds in seconds)
    ratios = f"{ratio(ortools, ssp)}, {ratio(ortools, simplex)}"
    return f"{name}: {costs.pop()}; {times}; {ratios}"


def ortools_run(path: Path) -> tuple[int, float]:
    """Solves the network of `path` with OR-tools and returns its cost and the seconds of
    `solve()`."""
    network = flow_network(path)
    solver = ortools_solver(network)
    start = time.perf_counter_ns()
    status = solver.solve()
    elapsed = (time.perf_counter_ns() - start) / 1e9
    if status != solver.OPTIMAL:
        raise RuntimeError(f"OR-tools min-cost flow on {path} ended with status {status}")
    return network.fixed_cost + solver.optimal_cost(), elapsed


def campion_run(binary: str, path: Path, algorithm: str) -> tuple[int, float]:
    """Solves the network of `path` with `campion flow min-cost` and returns its cost and the
    recorded seconds of the solve."""
    record = campion(binary, "min-cost", path, "--algorithm", algorithm, family="flow")
    found = cost(record)
    if found is None:
        raise RuntimeError(f"campion flow min-cost --algorithm {algorithm} found no flow for {path}")
    return found, record["statistics"]["elapsed_seconds"]


def milliseconds(seconds: list[float]) -> str:
    return f"{statistics.median(seconds) * 1e3:.2f} [{min(seconds) * 1e3:.2f}, {max(seconds) * 1e3:.2f}]"


def ratio(numerators: list[float], denominators: list[float]) -> str:
    """Returns the median of the paired ratios, with the least and greatest."""
    ratios = [numerator / denominator for numerator, denominator in zip(numerators, denominators, strict=True)]
    return f"{statistics.median(ratios):.2f} [{min(ratios):.2f}, {max(ratios):.2f}]"


def load() -> str:
    return " ".join(f"{average:.2f}" for average in os.getloadavg())


if __name__ == "__main__":
    sys.exit(main())
