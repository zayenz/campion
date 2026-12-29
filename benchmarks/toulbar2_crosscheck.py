"""Cross-checks Campion's exact PBQP solver against toulbar2.

This is an opt-in Tier 2 differential check in docs/testing-and-benchmarking.md.
For every instance of the manifests it is given, it runs `campion-bench`, which solves the
instance under the manifest's time limit with the solver that `--solver` gives, or the
manifest's own without it, converts the instance with `campion pbqp convert`, and solves that
with toulbar2 through `pytoulbar2` under the same limit. The conversion writes `.cfn`, which
holds negative costs, or `.wcsp` when the `.cfn` writer refuses the instance's labels, as it
does for the duplicate option labels of the instruction-selection generator. When both refuse
the instance, as they do for the decimal costs and `GR64:%0` register labels of LLVM graphs, it
writes `.pbqp`, drops the node labels, which do not change the optimum, and writes that as
`.cfn`. It prints one line per instance with both solve times, which form the gap baseline, and
the optimum.

Usage: python toulbar2_crosscheck.py CAMPION CAMPION_BENCH [--solver SOLVER] [MANIFEST...]
`just crosscheck-toulbar2 [--solver SOLVER] [MANIFEST...]` runs it with the optional `toulbar2`
dependency group. Without manifests it takes benchmarks/pbqp-dfs-bab.toml and
benchmarks/pbqp-public.toml.

An instance passes only when both solvers prove the same optimum, or both prove it
infeasible. It is reported as:

- `ok` when they agree;
- `MISMATCH` when both prove a result and the results differ;
- `UNPROVEN` when either solver stops at the limit without a proof, whatever it
  found. The line names the solver and shows the best cost found so far;
- `INEXACT` when toulbar2's costs are too large for its floats to hold them at the
  instance's decimal places, so neither its cost nor its proof can be compared exactly,
  or when toulbar2 refuses to read the file because its bound would overflow toulbar2's
  integer costs.

The script exits with 1 unless every instance is `ok`. Both solvers report costs at
the instance's scale: an i64 instance stores costs times 10 to its digits, and the
`.cfn` file carries those digits as its decimal places, while a `.wcsp` file holds only
instances without digits. pytoulbar2 reports costs as floats, which are exact at those
decimal places only while the float spacing at the cost's magnitude is finer than one
decimal step; beyond that the script reports `INEXACT` instead of comparing.
Campion's limit is wall-clock time and toulbar2's is CPU time, in whole seconds; both
times exclude reading the file.
"""

import argparse
import json
import math
import re
import subprocess
import sys
import time
import tomllib
from collections.abc import Mapping
from decimal import Decimal
from pathlib import Path
from typing import Any

from pbqp_primal import run_record

DEFAULT_MANIFESTS = [Path("benchmarks/pbqp-dfs-bab.toml"), Path("benchmarks/pbqp-public.toml")]
CACHE = Path("target/bench-cache")
CONVERTED = Path("target/toulbar2-crosscheck")
# The quoted label of a `.pbqp` node line, which may hold escaped quotes.
NODE_LABEL = re.compile(r'^(node \d+) "(?:[^"\\]|\\.)*"', re.MULTILINE)


def toulbar2(path: Path, limit: int, options: Mapping[str, int | bool]) -> dict[str, Any]:
    """Solves a `.cfn` or `.wcsp` file in this process with the given `pytoulbar2.pytb2.option` values and
    returns the best cost found, or None, its lower and upper bounds, the search nodes, whether a limit
    stopped the search and the seconds the solve took. All costs are pytoulbar2's floats. When reading the
    file already proves the instance infeasible, the result has no cost, infinite bounds and no nodes."""
    import pytoulbar2

    # The constructor builds the VAC algorithm that `vac` selects, so `vac` goes to it.
    problem = pytoulbar2.CFN(vac=int(options.get("vac", 0)))
    for name, value in options.items():
        setattr(pytoulbar2.pytb2.option, name, value)
    try:
        problem.Read(str(path))
    except pytoulbar2.pytb2.Contradiction:
        return {"cost": None, "lower": math.inf, "upper": math.inf, "nodes": 0, "limited": False, "seconds": 0.0}
    start = time.perf_counter()
    result = problem.Solve(timeLimit=limit)
    seconds = time.perf_counter() - start
    return {
        "cost": None if result is None else result[1],
        "lower": problem.GetDDualBound(),
        "upper": problem.GetUB(),
        "nodes": problem.GetNbNodes(),
        "limited": pytoulbar2.pytb2.option.limited,
        "seconds": seconds,
    }


def run_toulbar2(path: Path, limit: int, options: Mapping[str, int | bool] | None = None) -> dict[str, Any]:
    """Runs `toulbar2` in a child process, because toulbar2 keeps global state. When toulbar2
    refuses the file as it reads it, because its bound would overflow toulbar2's costs, the
    result holds toulbar2's message as `overflow` instead. Any other failure raises."""
    arguments = [sys.executable, __file__, "--toulbar2", str(path), str(limit), json.dumps(options or {})]
    child = subprocess.run(arguments, check=False, capture_output=True, text=True)
    if child.returncode != 0:
        overflow = read_time_overflow(child.returncode, child.stderr)
        if overflow is None:
            raise subprocess.CalledProcessError(child.returncode, arguments, child.stdout, child.stderr)
        return {"overflow": overflow, "seconds": 0.0}
    return json.loads(child.stdout.splitlines()[-1])


def read_time_overflow(returncode: int, stderr: str) -> str | None:
    """Returns toulbar2's message when the child exited with the error status of an uncaught
    exception after toulbar2 refused the file's bound as a cost overflow, else `None`. A
    signalled or otherwise failing child is not a refusal."""
    if returncode != 1:
        return None
    lines = [line.strip() for line in stderr.splitlines()]
    return next((line for line in lines if line.startswith("Error: bound generates Cost overflow")), None)


def convert(binary: str, instance: Path, name: str) -> Path:
    """Writes the instance for toulbar2 as `.cfn`, or as `.wcsp` if `.cfn` refuses it. If both
    refuse it, it writes `.pbqp`, drops the node labels there and writes that as `.cfn`."""
    errors = []

    def write(source: Path, converted: Path) -> bool:
        result = subprocess.run(
            [binary, "pbqp", "convert", str(source), str(converted)], check=False, capture_output=True, text=True
        )
        errors.append(result.stderr.strip())
        return result.returncode == 0

    for suffix in (".cfn", ".wcsp"):
        if write(instance, converted := CONVERTED / (name + suffix)):
            return converted
    if write(instance, labelled := CONVERTED / (name + ".pbqp")):
        unlabelled = CONVERTED / (name + ".unlabelled.pbqp")
        unlabelled.write_text(NODE_LABEL.sub(r"\1", labelled.read_text()))
        if write(unlabelled, converted := CONVERTED / (name + ".cfn")):
            return converted
    raise SystemExit("; ".join(errors))


def campion_result(record: dict[str, Any]) -> dict[str, Any]:
    """Returns the cost, at the instance's scale, whether the run proved it, and the
    seconds of a campion-bench record."""
    run = run_record(record)
    solution = run["solution"]
    return {
        "cost": None if solution is None else Decimal(solution["cost"]).scaleb(-run["costs"]["digits"]),
        "proved": run["status"] in ("optimal", "infeasible"),
        "seconds": run["statistics"]["elapsed_seconds"],
    }


def exact(value: float, digits: int) -> bool:
    """Whether a float that toulbar2 converted from an integer count of decimal steps
    identifies that count: its spacing must be finer than one step of 10 to the -digits.
    Infinite bounds are exact."""
    return math.isinf(value) or Decimal(math.ulp(value)) < Decimal(1).scaleb(-digits)


def verdict(ours: dict[str, Any], theirs: dict[str, Any], digits: int) -> tuple[str, str]:
    """Returns the verdict and the optimum, or what each solver found."""
    if "overflow" in theirs:
        return "INEXACT", f"toulbar2 refuses the costs: {theirs['overflow']}"
    floats = [value for value in (theirs["cost"], theirs["lower"], theirs["upper"]) if value is not None]
    if not all(exact(value, digits) for value in floats):
        return "INEXACT", f"toulbar2 costs {floats} cannot hold {digits} decimal places exactly"
    # Each float is then within half a step of its exact cost, so rounding recovers it,
    # and comparing the bounds compares their exact costs. The search proves its result
    # when the lower bound meets the upper bound, which is the best cost found, or the
    # file's bound when there is no solution.
    theirs_cost = None if theirs["cost"] is None else round(Decimal(theirs["cost"]), digits)
    theirs = theirs | {"proved": theirs["lower"] >= theirs["upper"]}
    shown = "infeasible" if ours["cost"] is None else str(ours["cost"])
    unproven = [name for name, result in (("campion", ours), ("toulbar2", theirs)) if not result["proved"]]
    if unproven:
        return "UNPROVEN", f"{' and '.join(unproven)} unproven: campion {ours['cost']}, toulbar2 {theirs_cost}"
    if ours["cost"] != theirs_cost:
        return "MISMATCH", f"campion {ours['cost']} != toulbar2 {theirs_cost}"
    return "ok", shown


def main() -> int:
    parser = argparse.ArgumentParser(description="Compare an exact PBQP solver with toulbar2.")
    parser.add_argument("campion", help="the campion binary")
    parser.add_argument("bench", help="the campion-bench binary")
    parser.add_argument("--solver", help="the solver for every manifest, by default each manifest's own")
    parser.add_argument("manifests", nargs="*", type=Path, default=DEFAULT_MANIFESTS)
    # In Python 3.11, `parse_args` refuses manifests that follow `--solver`.
    args = parser.parse_intermixed_args()

    override = [] if args.solver is None else ["--solver", args.solver]
    CONVERTED.mkdir(parents=True, exist_ok=True)
    failures = 0
    print(f"{'verdict':8} {'instance':24} {'as':5} {'limit':>5} {'campion':>9} {'toulbar2':>9}  optimum", flush=True)
    for manifest in args.manifests:
        spec = tomllib.loads(manifest.read_text())
        limit = spec["time_limit_seconds"]
        bench_run = subprocess.run([args.bench, str(manifest), *override], check=True, capture_output=True, text=True)
        records = {record["name"]: record for record in map(json.loads, bench_run.stdout.splitlines())}
        for entry in spec["instance"]:
            record = records[entry["name"]]
            converted = convert(args.campion, CACHE / f"{entry['sha256']}-{entry['name']}", entry["name"])
            ours = campion_result(record)
            theirs = run_toulbar2(converted, limit)
            outcome, optimum = verdict(ours, theirs, record["run"]["costs"]["digits"])
            failures += outcome != "ok"
            print(
                f"{outcome:8} {entry['name']:24} {converted.suffix:5} {limit:>4}s {ours['seconds']:>8.3f}s {theirs['seconds']:>8.3f}s"
                f"  {optimum}",
                flush=True,
            )
    print(f"{failures} failures")
    return 1 if failures else 0


if __name__ == "__main__":
    if sys.argv[1:2] == ["--toulbar2"]:
        print(json.dumps(toulbar2(Path(sys.argv[2]), int(sys.argv[3]), json.loads(sys.argv[4]))))
    else:
        sys.exit(main())
