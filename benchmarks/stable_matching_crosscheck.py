"""Cross-checks Campion's Gale-Shapley and stable roommates commands against the Python
`matching` package (MIT licence).

This is an opt-in Tier 2 check in docs/testing-and-benchmarking.md. For every instance of
benchmarks/stable-matching-gale-shapley.toml and benchmarks/stable-matching-roommates.toml it
runs `campion stable-matching two-sided <file> --json` or `campion stable-matching roommates
<file> --json` and reads the file with Iris and campion-stable-matching's own spec.

- Gale-Shapley: the proposer-optimal stable matching is unique, so the script compares
  Campion's matching with that of `matching`'s `HospitalResident` solved for the residents.
  A marriage instance is a hospitals/residents instance in which every capacity is one, and
  `HospitalResident` takes incomplete lists, so it takes every two-sided instance.
- Roommates: every stable matching of an instance matches the same agents, so the script
  compares whether a stable matching exists and how many agents it matches with `matching`'s
  `StableRoommates`. That needs complete lists and an even number of agents, since it counts
  a matching that leaves an agent unmatched as unstable.

The script checks that the reference takes an instance before comparing it, and reports an
instance that it cannot take as UNSUPPORTED, with the reason, rather than skip it. The
roommates instances with incomplete lists are therefore in
benchmarks/stable-matching-roommates-incomplete.toml, which the script does not read.

Usage: python stable_matching_crosscheck.py CAMPION CAMPION_BENCH. `just
crosscheck-stable-matching` runs it with the optional `stable-matching` dependency group. It
exits with 1 unless every instance agrees.
"""

import json
import subprocess
import sys
import time
import tomllib
import warnings
from pathlib import Path
from typing import Any, cast

import gecode_iris as iris
from matching.exceptions import NoStableMatchingWarning
from matching.games import HospitalResident, StableRoommates

CACHE = Path("target/bench-cache")
SPEC = Path("crates/campion-stable-matching/formats/stable.iris")
MANIFESTS = (Path("benchmarks/stable-matching-gale-shapley.toml"), Path("benchmarks/stable-matching-roommates.toml"))


class UnsupportedError(Exception):
    """An instance that the reference library cannot take."""


def proposer_optimal_matching(instance: iris.Data) -> list[int]:
    """Returns the receiver of each proposer, or 0 for an unmatched one, in the
    resident-optimal matching of `matching`'s `HospitalResident`."""
    proposer_lists = cast(list[list[int]], instance["proposer_list"])
    receiver_lists = cast(list[list[int]], instance["receiver_list"])
    capacities = cast(list[int], instance["capacity"])
    game = HospitalResident.create_from_dictionaries(
        dict(enumerate(proposer_lists, 1)), dict(enumerate(receiver_lists, 1)), dict(enumerate(capacities, 1))
    )
    pairs = game.solve(optimal="resident")
    receiver_of = {proposer.name: receiver.name for receiver, proposers in pairs.items() for proposer in proposers}
    return [receiver_of.get(proposer, 0) for proposer in range(1, len(proposer_lists) + 1)]


def stable_roommates_size(instance: iris.Data) -> int | None:
    """Returns the number of agents that `matching`'s `StableRoommates` matches, or None
    when it finds no stable matching. Raises UnsupportedError for an instance it cannot
    take."""
    agent_lists = cast(list[list[int]], instance["agent_list"])
    agent_count = len(agent_lists)
    if agent_count % 2:
        raise UnsupportedError(f"StableRoommates needs an even number of agents, not {agent_count}")
    incomplete = [agent for agent, ranked in enumerate(agent_lists, 1) if len(ranked) != agent_count - 1]
    if incomplete:
        raise UnsupportedError(
            f"StableRoommates needs complete lists, and {len(incomplete)} of {agent_count} agents, "
            f"the first being agent {incomplete[0]}, have incomplete ones"
        )
    game = StableRoommates.create_from_dictionary(dict(enumerate(agent_lists, 1)))
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        pairs = game.solve()
    if any(issubclass(warning.category, NoStableMatchingWarning) for warning in caught):
        return None
    return sum(partner is not None for partner in pairs.values())


def campion(binary: str, command: str, path: Path) -> dict[str, Any]:
    """Runs `campion stable-matching <command> <path> --json` and returns its run record,
    which is infeasible on exit code 3."""
    result = subprocess.run(
        [binary, "stable-matching", command, str(path), "--json"], check=False, capture_output=True, text=True
    )
    if result.returncode not in (0, 3):
        raise RuntimeError(f"campion stable-matching {command} {path} failed: {result.stderr.strip()}")
    return json.loads(result.stdout)


def comparison(binary: str, solver: str, path: Path) -> tuple[str, Any, Any]:
    """Returns what one instance compares, Campion's value and the reference's. Raises
    UnsupportedError when the reference cannot take the instance, before running
    Campion."""
    instance = iris.Spec.load(SPEC).read(path.read_bytes(), origin=str(path))
    match solver:
        case "stable.gale_shapley":
            reference = proposer_optimal_matching(instance)
            record = campion(binary, "two-sided", path)
            return "matching", record["solution"]["certificate"], reference
        case "stable.roommates":
            reference = stable_roommates_size(instance)
            record = campion(binary, "roommates", path)
            return "matched agents", record["solution"]["cost"] if record["solution"] else None, reference
        case _:
            raise ValueError(f"no reference for solver {solver}")


def summary(value: object) -> str:
    return f"{len(value)} values" if isinstance(value, list) else str(value)


def report(section: str, name: str, binary: str, solver: str, path: Path) -> bool:
    """Prints the line of one instance and returns whether it agrees."""
    start = time.perf_counter()
    try:
        what, ours, theirs = comparison(binary, solver, path)
    except UnsupportedError as reason:
        print(f"{'UNSUPPORTED':11} {section:28} {name:30} {reason}", flush=True)
        return False
    agrees = ours == theirs
    value = summary(ours) if agrees else f"{summary(ours)} != {summary(theirs)}"
    verdict = "ok" if agrees else "MISMATCH"
    print(f"{verdict:11} {section:28} {name:30} {what:15} {value} ({time.perf_counter() - start:.1f}s)", flush=True)
    return agrees


def main(binary: str, bench: str) -> int:
    # `matching` deep-copies its games, whose players refer to each other, which recurses
    # through every player of the larger instances.
    sys.setrecursionlimit(1_000_000)
    failures = 0
    for manifest in MANIFESTS:
        spec = tomllib.loads(manifest.read_text())
        if not spec.get("instance"):
            raise SystemExit(f"{manifest} names no instances to compare")
        paths = [CACHE / f"{entry['sha256']}-{entry['name']}" for entry in spec["instance"]]
        if not all(path.exists() for path in paths):
            # campion-bench materialises instances only as it runs them.
            subprocess.run([bench, str(manifest)], check=True, stdout=subprocess.DEVNULL)
        for entry, path in zip(spec["instance"], paths, strict=True):
            failures += not report(manifest.stem, entry["name"], binary, spec["solver"], path)
    print(f"{failures} failures")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]))
