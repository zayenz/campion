#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Runs exact PBQP configurations over both benchmark tracks and ranks them by the brief's rule.

This is the measurement that picks the default exact configuration in S5a (D17, BAB
integration, in the brief of .zdev/pbqp). The pairwise track is benchmarks/pbqp-gap.toml,
benchmarks/pbqp-dfs-bab.toml and benchmarks/pbqp-mid.toml; the compiler track is
benchmarks/pbqp-compiler.toml.

Usage:

    pbqp_study.py run BENCH OUT SOLVER...
    pbqp_study.py summarize OUT SOLVER... [--save PATH]

`run` derives one manifest per solver and track manifest under OUT/manifests/SOLVER, the
same file with its `solver` line replaced, so each run still names one solver per
manifest (ADR 0009). It runs them one after another with the campion-bench binary BENCH
and writes OUT/SOLVER/STEM.jsonl and STEM.err. It refuses to overwrite earlier output, and
stops when campion-bench fails or a result contradicts a known value.

`summarize` reads those records and computes, for each solver and track, the instances
proved (optimal or infeasible) and PAR2, the mean of each run's seconds when it proved its
result and twice the time limit otherwise. The solver's score averages the two tracks, so
each weighs the same however many instances it holds. It ranks solvers by proved score,
then by PAR2 score. Under an equal proved score, a PAR2 score less than 1% above the best counts
as a tie, and a tie goes to the solver with fewer non-default features: consistency first
(AC* before FDAC before EDAC, each before its variant with the alternating DAC root), then dead-end
elimination (off before restricted before restricted with the root's every-pair pass), then RII
(off before on), then ordering (LLVM's rule
before the others, which rank alike). Among tied solvers with equal features, the lower
PAR2 score wins. It prints Markdown tables and writes the figures as JSON, to
OUT/summary.json unless given --save.

`just pbqp-study ARGS` builds campion-bench in release and runs this script.
"""

import argparse
import json
import re
import subprocess
import sys
import tomllib
from collections.abc import Iterable
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any

TRACKS = {
    "pairwise": ["benchmarks/pbqp-gap.toml", "benchmarks/pbqp-dfs-bab.toml", "benchmarks/pbqp-mid.toml"],
    "compiler": ["benchmarks/pbqp-compiler.toml"],
}
TIME_LIMIT_SECONDS = 60
SOLVER_LINE = re.compile(r'^solver = "[^"]*"$', re.MULTILINE)
CONTRADICTION_EXIT = 3
# Less than this fraction above the best PAR2 score, solvers with the same proved score tie.
TIE_MARGIN = 0.01
CONSISTENCIES = ["", "fdac", "fdac_alt", "edac", "edac_alt"]
DEAD_END_ELIMINATIONS = ["", "dee", "dee_sns"]


def main() -> int:
    parser = argparse.ArgumentParser(description="Run and rank exact PBQP configurations on both tracks.")
    commands = parser.add_subparsers(dest="command", required=True)
    run_parser = commands.add_parser("run", help="run each solver over every track manifest")
    run_parser.add_argument("bench", help="the campion-bench binary")
    run_parser.add_argument("out", type=Path)
    run_parser.add_argument("solvers", nargs="+")
    summarize_parser = commands.add_parser("summarize", help="rank the solvers from their records")
    summarize_parser.add_argument("out", type=Path)
    summarize_parser.add_argument("solvers", nargs="+")
    summarize_parser.add_argument("--save", type=Path, help="where to write the JSON; OUT/summary.json by default")
    args = parser.parse_args()

    if args.command == "run":
        for solver in args.solvers:
            run(args.bench, args.out, solver)
        return 0
    summary = summarize(args.out, args.solvers)
    print(render(summary))
    save = args.save or args.out / "summary.json"
    save.write_text(json.dumps(summary, indent=2) + "\n")
    return 0


def run(bench: str, out: Path, solver: str) -> None:
    """Runs campion-bench with `solver` on every track manifest, one manifest at a time."""
    for manifest in (Path(path) for paths in TRACKS.values() for path in paths):
        records = out / solver / f"{manifest.stem}.jsonl"
        if records.exists():
            raise SystemExit(f"{records} exists; remove it or choose another output directory")
        derived = out / "manifests" / solver / manifest.name
        derived.parent.mkdir(parents=True, exist_ok=True)
        derived.write_text(with_solver(manifest.read_text(), solver, manifest))
        records.parent.mkdir(parents=True, exist_ok=True)
        print(f"{solver}: {manifest}", file=sys.stderr, flush=True)
        with records.open("w") as stdout, records.with_suffix(".err").open("w") as stderr:
            status = subprocess.run([bench, str(derived)], stdout=stdout, stderr=stderr, check=False).returncode
        if status == CONTRADICTION_EXIT:
            raise SystemExit(f"{solver} contradicts a known value on {manifest}; see {records.with_suffix('.err')}")
        if status != 0:
            raise SystemExit(f"campion-bench failed with {status} on {derived}; see {records.with_suffix('.err')}")


def with_solver(text: str, solver: str, manifest: Path) -> str:
    """Returns the manifest text with its one top-level `solver` line naming `solver`."""
    if len(SOLVER_LINE.findall(text)) != 1:
        raise SystemExit(f"{manifest} must have exactly one `solver = ...` line")
    return SOLVER_LINE.sub(f'solver = "{solver}"', text)


@dataclass
class TrackResult:
    instances: int
    proved: int
    par2: float
    nodes: int

    @property
    def proved_fraction(self) -> float:
        return self.proved / self.instances


def summarize(out: Path, solvers: list[str]) -> dict[str, Any]:
    """Returns each solver's per-track results and scores, the ranking, the chosen solver and the commit."""
    commits = set()
    results: dict[str, dict[str, TrackResult]] = {}
    for solver in solvers:
        results[solver] = {}
        for track, manifests in TRACKS.items():
            records = [record for manifest in manifests for record in load_records(out, solver, Path(manifest))]
            commits |= {(record["commit"] or {}).get("id") for record in records}
            results[solver][track] = track_result(records)
    if len(commits) != 1:
        raise SystemExit(f"the records come from more than one commit: {sorted(map(str, commits))}")

    scores = {
        solver: {
            "proved_score": mean(result.proved_fraction for result in tracks.values()),
            "par2_score": mean(result.par2 for result in tracks.values()),
        }
        for solver, tracks in results.items()
    }
    ranking = sorted(solvers, key=lambda solver: (-scores[solver]["proved_score"], scores[solver]["par2_score"]))
    tied = tied_with_leader(ranking, scores)
    chosen = min(tied, key=lambda solver: (features(solver), scores[solver]["par2_score"]))
    return {
        "commit": commits.pop(),
        "time_limit_seconds": TIME_LIMIT_SECONDS,
        "tracks": TRACKS,
        "solvers": {
            solver: {"tracks": {track: asdict(result) for track, result in tracks.items()}} | scores[solver]
            for solver, tracks in results.items()
        },
        "ranking": ranking,
        "tied_with_leader": tied,
        "chosen": chosen,
    }


def tied_with_leader(ranking: list[str], scores: dict[str, dict[str, float]]) -> list[str]:
    """Returns the ranked solvers with the leader's proved score and a PAR2 score less than TIE_MARGIN above its."""
    leader = scores[ranking[0]]
    return [
        solver
        for solver in ranking
        if scores[solver]["proved_score"] == leader["proved_score"]
        and scores[solver]["par2_score"] < leader["par2_score"] * (1 + TIE_MARGIN)
    ]


def load_records(out: Path, solver: str, manifest: Path) -> list[dict[str, Any]]:
    """Returns the records of one solver on one manifest, checking that each entry ran once at the study's
    limit under that solver."""
    names = [entry["name"] for entry in tomllib.loads(manifest.read_text())["instance"]]
    path = out / solver / f"{manifest.stem}.jsonl"
    records = [json.loads(line) for line in path.read_text().splitlines()]
    if [record["name"] for record in records] != names:
        raise SystemExit(f"{path} does not hold one record per entry of {manifest}")
    for record in records:
        run = record["run"]
        if run["solver"]["id"] != solver or run["limits"]["time_seconds"] != TIME_LIMIT_SECONDS:
            raise SystemExit(f"{path}: {record['name']} did not run {solver} at {TIME_LIMIT_SECONDS} s")
    return records


def track_result(records: list[dict[str, Any]]) -> TrackResult:
    proved = [record["run"]["status"] in ("optimal", "infeasible") for record in records]
    seconds = [
        record["run"]["statistics"]["elapsed_seconds"] if done else 2 * TIME_LIMIT_SECONDS
        for record, done in zip(records, proved, strict=True)
    ]
    return TrackResult(
        instances=len(records),
        proved=sum(proved),
        par2=mean(seconds),
        nodes=sum(record["run"]["statistics"]["nodes"] for record in records),
    )


def features(solver: str) -> tuple[int, int, int, int]:
    """Returns the non-default features of a `pbqp.dfs_bab[_ORDER][_CONSISTENCY][_dee|_dee_sns][_rii]` id
    as a key that sorts fewer features first: the consistency's rank, the dead-end elimination's rank,
    whether RII is on, whether the ordering is not LLVM's rule. The other orderings rank alike. A
    consistency with the alternating DAC root (`_alt`) ranks just after the same consistency without
    it."""
    match = re.fullmatch(
        r"pbqp\.dfs_bab(?:_(ratio|max_degree|wdeg))?(?:_(fdac|edac|fdac_alt|edac_alt))?(?:_(dee|dee_sns))?(_rii)?",
        solver,
    )
    if match is None:
        raise SystemExit(f"{solver} is not an id of the form pbqp.dfs_bab[_ORDER][_CONSISTENCY][_dee|_dee_sns][_rii]")
    ordering, consistency, dee, rii = match.groups()
    return (
        CONSISTENCIES.index(consistency or ""),
        DEAD_END_ELIMINATIONS.index(dee or ""),
        int(rii is not None),
        int(ordering is not None),
    )


def mean(values: Iterable[float]) -> float:
    items = list(values)
    return sum(items) / len(items)


def render(summary: dict[str, Any]) -> str:
    """Returns the summary as Markdown: one table per track, then the ranking."""
    solvers = summary["solvers"]
    lines = [f"Commit `{summary['commit']}`, {summary['time_limit_seconds']} s per run.", ""]
    for track in summary["tracks"]:
        lines += [f"**{track}**", "", "| Configuration | Proved | PAR2 (s) | Nodes |", "|---|---:|---:|---:|"]
        for solver in summary["ranking"]:
            result = solvers[solver]["tracks"][track]
            lines.append(
                f"| `{solver}` | {result['proved']}/{result['instances']} | {result['par2']:.2f} | {result['nodes']:,} |"
            )
        lines.append("")
    best = solvers[summary["ranking"][0]]["par2_score"]
    lines += [
        "**Aggregated**",
        "",
        "| Rank | Configuration | Proved score | PAR2 score (s) | PAR2 above the best |",
        "|---:|---|---:|---:|---:|",
    ]
    for rank, solver in enumerate(summary["ranking"], start=1):
        scores = solvers[solver]
        margin = scores["par2_score"] / best - 1
        lines.append(
            f"| {rank} | `{solver}` | {scores['proved_score']:.4f} | {scores['par2_score']:.2f} | {margin:.1%} |"
        )
    lines += ["", f"Tied with the leader: {', '.join(summary['tied_with_leader'])}. Chosen: `{summary['chosen']}`."]
    return "\n".join(lines)


if __name__ == "__main__":
    sys.exit(main())
