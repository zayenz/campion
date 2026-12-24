#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Solves each instance of a PBQP manifest with the proof-logging solvers and checks every proof with VeriPB.

This is an opt-in Tier 2 check in docs/testing-and-benchmarking.md. It runs `campion-bench` on the
manifest, which fetches or generates each instance into target/bench-cache. Then, for each
instance and each solver that logs proofs, whatever the manifest's `solver`, it solves the
instance twice with `campion pbqp solve` under the manifest's time limit: once plainly and
once with `--opb --proof`, each timed by wall clock, so the proof run's time includes
writing the model and the proof. It runs VeriPB on the model and proof under a timeout of
its own. A run that stops at the time limit still writes a proof of its bounds.

Usage: python proof_check.py CAMPION CAMPION_BENCH VERIPB MANIFEST TIMEOUT_SECONDS [ALGORITHM...].
`just proof-check [MANIFEST] [TIMEOUT] [ALGORITHM...]` runs it, on benchmarks/pbqp-proof.toml
with a 600-second timeout and every proof-logging solver unless told otherwise.

The proof run may write files of at most 4 GiB each, or PROOF_CHECK_MAX_BYTES bytes when
that is set; a run that would write more is an `error`, and its partial files are deleted.

Each run is reported as:

- `accepted` when VeriPB verifies the proof;
- `rejected` when VeriPB refuses it;
- `timeout` when VeriPB does not finish within the timeout;
- `error` when a solve fails or writes no proof, or when both solves finished with
  different node counts, since proof logging must not change the search.

Each line also shows the solve status, the node count and seconds of the plain and the
proof run, the proof's size, VeriPB's seconds and the proof's conclusion. The script ends
with the count of each verdict. It exits with 1 if a proof is rejected, a run is an error,
or the proof of a finished solve, optimal or infeasible, is not accepted; a VeriPB timeout
on a stopped solve is only reported. Only the files of rejected proofs and of errors below
the size cap stay in target/proofs; the others are deleted once their line is printed.
"""

import json
import os
import resource
import signal
import subprocess
import sys
import time
import tomllib
from collections import Counter
from dataclasses import dataclass
from pathlib import Path

CACHE = Path("target/bench-cache")
PROOFS = Path("target/proofs")
# The solvers that log proofs, by their names on the command line: each depth-first one
# followed by its variant with RII during search, then hybrid best-first search,
# depth-first search with Luby restarts, depth-first search with the alternating DAC root,
# depth-first search with restricted dead-end elimination, depth-first search with VAC
# at the root and down to depth 2, depth-first search with a local-search seed, and
# depth-first search with the LAP clique bound.
ALGORITHMS = [
    "dfs-bab",
    "dfs-bab-rii",
    "dfs-bab-wdeg-edac",
    "dfs-bab-wdeg-edac-rii",
    "dfs-bab-wdeg-edac-rii-root",
    "hbfs-wdeg-edac",
    "dfs-bab-wdeg-edac-luby",
    "dfs-bab-wdeg-edac-alt",
    "dfs-bab-wdeg-edac-dee",
    "dfs-bab-wdeg-vac-root",
    "dfs-bab-wdeg-vac",
    "dfs-bab-wdeg-edac-ls",
    "dfs-bab-wdeg-edac-lap",
]
# The exit codes of `campion pbqp solve` that come with a result, and with a proof
# in proof mode: a solution, an infeasible instance, or a stop without either.
RESULT_EXITS = {0, 3, 4}
FINISHED = {"optimal", "infeasible"}
# The largest file that a proof run may write, and the error of a run that tries to write more.
MAX_BYTES = int(os.environ.get("PROOF_CHECK_MAX_BYTES", str(4 << 30)))
SIZE_CAP_ERROR = f"the proof exceeded the size cap of {MAX_BYTES} bytes"


@dataclass
class Solve:
    """One run of `campion pbqp solve`."""

    status: str
    nodes: int
    seconds: float


def solve(binary: str, instance: Path, algorithm: str, limit: int, proof_files: list[str]) -> Solve | str:
    """Solves the instance, with `proof_files` as extra arguments. Returns the run, or its error
    output if it gave no result."""
    command = [binary, "pbqp", "solve", str(instance), "--algorithm", algorithm, "--time-limit", str(limit)]
    start = time.perf_counter()
    result = subprocess.run(
        command + proof_files + ["--json"], check=False, capture_output=True, text=True, preexec_fn=cap_file_size
    )
    seconds = time.perf_counter() - start
    if result.returncode == -signal.SIGXFSZ:
        return SIZE_CAP_ERROR
    if result.returncode not in RESULT_EXITS:
        return result.stderr.strip()
    report = json.loads(result.stdout)
    return Solve(report["status"], report["statistics"]["nodes"], seconds)


def cap_file_size() -> None:
    """Limits each file that the solve writes to MAX_BYTES; a larger write raises SIGXFSZ."""
    resource.setrlimit(resource.RLIMIT_FSIZE, (MAX_BYTES, MAX_BYTES))


def verify(veripb: str, opb: Path, proof: Path, timeout: int) -> tuple[str, float, str]:
    """Runs VeriPB and returns its verdict, its seconds and its last output line."""
    start = time.perf_counter()
    try:
        result = subprocess.run(
            [veripb, str(opb), str(proof)], check=False, capture_output=True, text=True, timeout=timeout
        )
    except subprocess.TimeoutExpired:
        return "timeout", time.perf_counter() - start, ""
    seconds = time.perf_counter() - start
    output = (result.stdout + result.stderr).strip().splitlines()
    return ("accepted" if result.returncode == 0 else "rejected"), seconds, output[-1] if output else ""


def conclusion(proof: Path) -> str:
    """Returns the bounds of the proof's conclusion line, which ends the proof."""
    with proof.open("rb") as file:
        file.seek(max(0, proof.stat().st_size - 4096))
        tail = file.read().decode(errors="replace")
    for line in reversed(tail.splitlines()):
        if line.startswith("conclusion "):
            return line.removeprefix("conclusion ").removesuffix(" ;")
    return "no conclusion"


def check(
    binary: str, veripb: str, instance: Path, name: str, algorithm: str, limit: int, timeout: int
) -> tuple[str, bool]:
    """Solves and checks one instance with one solver and prints its line. Returns the verdict
    and whether it fails the check."""
    opb, proof = PROOFS / f"{name}.{algorithm}.opb", PROOFS / f"{name}.{algorithm}.pbp"
    plain = solve(binary, instance, algorithm, limit, [])
    # The solve writes the model and the proof to temporary files beside them, which it
    # renames once both are complete.
    earlier = set(PROOFS.glob(".tmp*"))
    logged = solve(binary, instance, algorithm, limit, ["--opb", str(opb), "--proof", str(proof)])
    if logged == SIZE_CAP_ERROR:
        for partial in set(PROOFS.glob(".tmp*")) - earlier:
            partial.unlink()
    if isinstance(plain, str) or isinstance(logged, str):
        error = plain if isinstance(plain, str) else logged
        print(f"{'error':8} {name:24} {algorithm:21} {error}", flush=True)
        return "error", True
    runs = f"{logged.status:10} {plain.nodes:>9} {logged.nodes:>9} {plain.seconds:>8.2f} {logged.seconds:>8.2f}"
    megabytes = proof.stat().st_size / 1e6
    if plain.status in FINISHED and logged.status in FINISHED and plain.nodes != logged.nodes:
        print(
            f"{'error':8} {name:24} {algorithm:21} {runs} {megabytes:>8.1f} {'-':>8}  the node counts differ",
            flush=True,
        )
        return "error", True
    verdict, seconds, last = verify(veripb, opb, proof, timeout)
    shown = conclusion(proof) if verdict == "accepted" else last
    print(f"{verdict:8} {name:24} {algorithm:21} {runs} {megabytes:>8.1f} {seconds:>8.2f}  {shown}", flush=True)
    if verdict in ("accepted", "timeout"):
        opb.unlink()
        proof.unlink()
    fails = verdict == "rejected" or (verdict != "accepted" and logged.status in FINISHED)
    return verdict, fails


def main(binary: str, bench: str, veripb: str, manifest: str, timeout: str, *algorithms: str) -> int:
    spec = tomllib.loads(Path(manifest).read_text())
    limit = spec["time_limit_seconds"]
    subprocess.run([bench, manifest], check=True, capture_output=True, text=True)
    PROOFS.mkdir(parents=True, exist_ok=True)
    verdicts = Counter()
    failed = False
    print(
        f"{'verdict':8} {'instance':24} {'solver':21} {'status':10} {'nodes':>9} {'proof':>9} "
        f"{'solve s':>8} {'proof s':>8} {'proof MB':>8} {'veripb s':>8}  conclusion",
        flush=True,
    )
    for entry in spec["instance"]:
        name = entry["name"]
        instance = CACHE / f"{entry['sha256']}-{name}"
        for algorithm in algorithms or ALGORITHMS:
            verdict, fails = check(binary, veripb, instance, name, algorithm, limit, int(timeout))
            verdicts[verdict] += 1
            failed |= fails
    print(", ".join(f"{verdicts[verdict]} {verdict}" for verdict in ("accepted", "rejected", "timeout", "error")))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]))
