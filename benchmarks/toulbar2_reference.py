"""Measures toulbar2's reference configurations on a manifest's instances.

This repeats the toulbar2 side of the gap study in .zdev/pbqp/background/toulbar2-gap.md.
For every instance of the manifest it converts the cached file with `campion pbqp convert`
and solves it with toulbar2 through `pytoulbar2`, once per configuration and consistency
level, each run in a fresh process. The configurations are:

- `defaults`: toulbar2's defaults, with only `LcLevel` set;
- `bare`: plain depth-first branch and bound with every search extra off, the closest
  match to `pbqp.dfs_bab` (see Evaluation in the brief of .zdev/pbqp);
- `vac`: toulbar2's defaults with VAC in preprocessing (`vac` 1), the reference for
  `pbqp.dfs_bab_wdeg_vac_root`.

`LcLevel` is 1 for AC*, 3 for FDAC* and 4 for EDAC*, toulbar2's default.

Usage: python toulbar2_reference.py CAMPION MANIFEST [--limit SECONDS] [--lc-level N]...
[--configuration NAME]... `just toulbar2-reference` runs it with the optional `toulbar2`
dependency group. The instances must already be in target/bench-cache; `just bench
MANIFEST` fetches them.

It prints one JSON line per run with the instance, the configuration, the options it set,
the limit, the status (`optimal`, `infeasible` or `limit`), the best cost found or null,
the bound, named as in run records and a lower bound because PBQP minimises, the search
nodes and the seconds. Costs are pytoulbar2's floats at the
instance's scale. The limit defaults to the manifest's and is toulbar2's CPU time.
"""

import argparse
import json
import sys
import tomllib
from pathlib import Path
from typing import Any

from toulbar2_crosscheck import CACHE, CONVERTED, convert, run_toulbar2

BARE = {
    "hbfs": 0,
    "weightedDegree": 0,
    "lastConflict": False,
    "DEE": 0,
    "elimDegree": -1,
    "elimDegree_preprocessing": -1,
    "dichotomicBranching": 0,
}
CONFIGURATIONS: dict[str, dict[str, int | bool]] = {"defaults": {}, "bare": BARE, "vac": {"vac": 1}}


def main() -> int:
    parser = argparse.ArgumentParser(description="Measure toulbar2's reference configurations on a manifest.")
    parser.add_argument("campion", help="the campion binary, which converts the instances")
    parser.add_argument("manifest", type=Path)
    parser.add_argument("--limit", type=int, help="seconds per run; the manifest's limit by default")
    parser.add_argument("--lc-level", type=int, choices=(1, 3, 4), action="append", dest="lc_levels")
    parser.add_argument("--configuration", choices=CONFIGURATIONS, action="append", dest="configurations")
    args = parser.parse_args()

    spec = tomllib.loads(args.manifest.read_text())
    limit = spec["time_limit_seconds"] if args.limit is None else args.limit
    instances = [(entry["name"], CACHE / f"{entry['sha256']}-{entry['name']}") for entry in spec["instance"]]
    missing = [str(path) for _, path in instances if not path.exists()]
    if missing:
        raise SystemExit(f"missing instances {missing}; run `just bench {args.manifest}` to fetch them")

    CONVERTED.mkdir(parents=True, exist_ok=True)
    for name, path in instances:
        converted = convert(args.campion, path, name)
        for configuration in args.configurations or list(CONFIGURATIONS):
            for lc_level in args.lc_levels or [1, 4]:
                settings = CONFIGURATIONS[configuration] | {"LcLevel": lc_level}
                result = run_toulbar2(converted, limit, settings)
                print(json.dumps(record(name, configuration, settings, limit, result)), flush=True)
    return 0


def record(
    instance: str, configuration: str, settings: dict[str, int | bool], limit: int, result: dict[str, Any]
) -> dict[str, Any]:
    """Returns the output line of one run. A run proves its result when no limit stopped it, or when its
    lower bound meets the upper bound, which is the best cost found, or the file's bound when there is no
    solution. Without HBFS toulbar2 does not raise its lower bound when the search finishes, so a proved
    run reports the upper bound as its lower bound."""
    proved = not result["limited"] or result["lower"] >= result["upper"]
    status = "limit" if not proved else "infeasible" if result["cost"] is None else "optimal"
    return {
        "instance": instance,
        "configuration": configuration,
        "settings": settings,
        "limit_seconds": limit,
        "status": status,
        "cost": result["cost"],
        "bound": result["upper"] if proved else result["lower"],
        "nodes": result["nodes"],
        "seconds": round(result["seconds"], 3),
    }


if __name__ == "__main__":
    sys.exit(main())
