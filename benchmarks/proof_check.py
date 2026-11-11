#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Solves each instance of a PBQP manifest with proof logging and checks every proof with VeriPB.

This is an opt-in Tier 2 check in docs/architecture.md. It runs `campion-bench` on the
manifest, which fetches or generates each instance into target/bench-cache, then solves
each instance with `campion pbqp solve --opb --proof` under the manifest's solver and
time limit, and runs VeriPB on the model and proof that the solve wrote, under a timeout
of its own. A run that stops at the time limit still writes a proof of its bounds.

Usage: python proof_check.py CAMPION CAMPION_BENCH VERIPB MANIFEST TIMEOUT_SECONDS.
`just proof-check [MANIFEST] [TIMEOUT]` runs it, on benchmarks/pbqp-proof.toml with a
600-second timeout unless told otherwise.

Each instance is reported as:

- `accepted` when VeriPB verifies the proof;
- `rejected` when VeriPB refuses it;
- `timeout` when VeriPB does not finish within the timeout;
- `error` when the solve writes no proof.

Each line also shows the solve status and the proof's conclusion. The script ends with
the count of each verdict and exits with 1 unless every proof is accepted. The files stay
in target/proofs.
"""

import json
import subprocess
import sys
import time
import tomllib
from collections import Counter
from pathlib import Path

CACHE = Path("target/bench-cache")
PROOFS = Path("target/proofs")
# The manifest solvers that log proofs, with their names on the command line.
ALGORITHMS = {"pbqp.dfs_bab": "dfs-bab", "pbqp.dfs_bab_wdeg_edac": "dfs-bab-wdeg-edac"}
# The exit codes of `campion pbqp solve` that come with a proof: a solution, an
# infeasible instance, or a stop without either.
PROVED_EXITS = {0, 3, 4}


def solve(binary: str, instance: Path, algorithm: str, limit: int, opb: Path, proof: Path) -> tuple[str | None, str]:
    """Solves the instance with proof logging. Returns the run's status, or None if it wrote no
    proof, and the error output."""
    result = subprocess.run(
        [binary, "pbqp", "solve", str(instance), "--algorithm", algorithm, "--time-limit", str(limit)]
        + ["--opb", str(opb), "--proof", str(proof), "--json"],
        check=False,
        capture_output=True,
        text=True,
    )
    if result.returncode not in PROVED_EXITS:
        return None, result.stderr.strip()
    return json.loads(result.stdout)["status"], ""


def verify(veripb: str, opb: Path, proof: Path, timeout: int) -> tuple[str, float, str]:
    """Runs VeriPB and returns its verdict, its seconds and its last output line."""
    start = time.perf_counter()
    try:
        result = subprocess.run([veripb, str(opb), str(proof)], check=False, capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return "timeout", time.perf_counter() - start, ""
    seconds = time.perf_counter() - start
    output = (result.stdout + result.stderr).strip().splitlines()
    return ("accepted" if result.returncode == 0 else "rejected"), seconds, output[-1] if output else ""


def conclusion(proof: Path) -> str:
    """Returns the bounds of the proof's conclusion line."""
    for line in reversed(proof.read_text().splitlines()):
        if line.startswith("conclusion "):
            return line.removeprefix("conclusion ").removesuffix(" ;")
    return "no conclusion"


def main(binary: str, bench: str, veripb: str, manifest: str, timeout: str) -> int:
    spec = tomllib.loads(Path(manifest).read_text())
    algorithm = ALGORITHMS.get(spec["solver"])
    if algorithm is None:
        raise SystemExit(f"{spec['solver']} logs no proofs; use one of {', '.join(ALGORITHMS)}")
    limit = spec["time_limit_seconds"]
    subprocess.run([bench, manifest], check=True, capture_output=True, text=True)
    PROOFS.mkdir(parents=True, exist_ok=True)
    verdicts = Counter()
    print(f"{'verdict':8} {'instance':24} {'status':10} {'veripb':>9}  conclusion", flush=True)
    for entry in spec["instance"]:
        name = entry["name"]
        opb, proof = PROOFS / f"{name}.opb", PROOFS / f"{name}.pbp"
        status, error = solve(binary, CACHE / f"{entry['sha256']}-{name}", algorithm, limit, opb, proof)
        if status is None:
            verdicts["error"] += 1
            print(f"{'error':8} {name:24} {'-':10} {'-':>9}  {error}", flush=True)
            continue
        verdict, seconds, last = verify(veripb, opb, proof, int(timeout))
        verdicts[verdict] += 1
        shown = conclusion(proof) if verdict == "accepted" else last
        print(f"{verdict:8} {name:24} {status:10} {seconds:>8.2f}s  {shown}", flush=True)
    print(", ".join(f"{verdicts[verdict]} {verdict}" for verdict in ("accepted", "rejected", "timeout", "error")))
    return 0 if verdicts["accepted"] == len(spec["instance"]) else 1


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]))
