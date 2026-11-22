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
then by PAR2 score. Under an equal proved score, a PAR2 score less than 1% above the best
counts as a tie, and a tie goes to the solver with fewer non-default features, compared in
this order: consistency (AC* before FDAC before EDAC, each before its variant with the
alternating DAC root), dead-end elimination (off before restricted before restricted with the
root's every-pair pass), RII (off before on), ordering (LLVM's rule before the others, which
rank alike), search strategy (DFS before HBFS) and restart policy (none before Luby). Among
tied solvers with equal features, the lower PAR2 score wins. Each solver's features come from
its entry in CONFIGURATIONS, which every solver the study ranks needs. Solvers whose entries
differ only in their ordering form a group, and the summary reports each group's spread across
its orderings. It prints Markdown tables and writes the figures as JSON, to OUT/summary.json
unless given --save.

Beside the ranking, which they do not change, `summarize` reports for each solver and track the
mean primal integral and the mean time to the reference, with the number of runs that reached
it, from each run's anytime trace and its entry's `known` value, as benchmarks/pbqp_primal.py
defines them. It lists the instances excluded for lack of a reference and the runs that beat
their reference.

`just pbqp-study ARGS` builds campion-bench in release and runs this script.
"""

import argparse
import json
import re
import subprocess
import sys
import tomllib
from collections.abc import Iterable
from dataclasses import asdict, dataclass, replace
from pathlib import Path
from typing import Any

from pbqp_primal import primal_result

TRACKS = {
    "pairwise": ["benchmarks/pbqp-gap.toml", "benchmarks/pbqp-dfs-bab.toml", "benchmarks/pbqp-mid.toml"],
    "compiler": ["benchmarks/pbqp-compiler.toml"],
}
TIME_LIMIT_SECONDS = 60
SOLVER_LINE = re.compile(r'^solver = "[^"]*"$', re.MULTILINE)
CONTRADICTION_EXIT = 3
# Less than this fraction above the best PAR2 score, solvers with the same proved score tie.
TIE_MARGIN = 0.01


@dataclass(frozen=True)
class Configuration:
    """The settings of an exact configuration that the tie-break compares, each a value from the
    matching rank list below, defaulting to those of `pbqp.dfs_bab`. Every configuration uses
    binary branching and the `pbqp.rn_llvm` seed; EDAC has a budget of 10,000 repairs."""

    consistency: str = "ac"
    dee: str = "off"
    rii: bool = False
    ordering: str = "llvm"
    strategy: str = "dfs"
    restart: str = "none"


# Each list ranks a setting's values from the default; a value's rank is its index.
CONSISTENCIES = ["ac", "fdac", "fdac_alt", "edac", "edac_alt"]
DEAD_END_ELIMINATIONS = ["off", "dee", "dee_sns"]
ORDERINGS = {"llvm": 0, "ratio": 1, "max_degree": 1, "wdeg": 1}
STRATEGIES = ["dfs", "hbfs"]
RESTARTS = ["none", "luby"]

WDEG_EDAC = Configuration(consistency="edac", ordering="wdeg")
# The sequential exact configurations the study can rank, by id; see `exact::Config::NAMED`.
CONFIGURATIONS = {
    "pbqp.dfs_bab": Configuration(),
    "pbqp.dfs_bab_rii": Configuration(rii=True),
    "pbqp.dfs_bab_ratio": Configuration(ordering="ratio"),
    "pbqp.dfs_bab_max_degree": Configuration(ordering="max_degree"),
    "pbqp.dfs_bab_wdeg": Configuration(ordering="wdeg"),
    "pbqp.dfs_bab_fdac": Configuration(consistency="fdac"),
    "pbqp.dfs_bab_edac": Configuration(consistency="edac"),
    "pbqp.dfs_bab_max_degree_edac": Configuration(consistency="edac", ordering="max_degree"),
    "pbqp.dfs_bab_wdeg_fdac": Configuration(consistency="fdac", ordering="wdeg"),
    "pbqp.dfs_bab_wdeg_edac": WDEG_EDAC,
    "pbqp.dfs_bab_wdeg_fdac_rii": Configuration(consistency="fdac", ordering="wdeg", rii=True),
    "pbqp.dfs_bab_wdeg_edac_rii": replace(WDEG_EDAC, rii=True),
    "pbqp.dfs_bab_wdeg_fdac_alt": Configuration(consistency="fdac_alt", ordering="wdeg"),
    "pbqp.dfs_bab_wdeg_edac_alt": replace(WDEG_EDAC, consistency="edac_alt"),
    "pbqp.dfs_bab_wdeg_edac_dee": replace(WDEG_EDAC, dee="dee"),
    "pbqp.dfs_bab_wdeg_edac_dee_sns": replace(WDEG_EDAC, dee="dee_sns"),
    "pbqp.dfs_bab_edac_luby": Configuration(consistency="edac", restart="luby"),
    "pbqp.dfs_bab_max_degree_edac_luby": Configuration(consistency="edac", ordering="max_degree", restart="luby"),
    "pbqp.dfs_bab_wdeg_edac_luby": replace(WDEG_EDAC, restart="luby"),
    "pbqp.hbfs_edac": Configuration(consistency="edac", strategy="hbfs"),
    "pbqp.hbfs_max_degree_edac": Configuration(consistency="edac", ordering="max_degree", strategy="hbfs"),
    "pbqp.hbfs_wdeg_edac": replace(WDEG_EDAC, strategy="hbfs"),
}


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
    primal: dict[str, dict[str, Any]] = {}
    for solver in solvers:
        results[solver] = {}
        primal[solver] = {}
        for track, manifests in TRACKS.items():
            records = [record for manifest in manifests for record in load_records(out, solver, Path(manifest))]
            commits |= {(record["commit"] or {}).get("id") for record in records}
            results[solver][track] = track_result(records)
            primal[solver][track] = asdict(primal_result(records, TIME_LIMIT_SECONDS))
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
    summary_solvers = {
        solver: {
            "configuration": asdict(configuration(solver)),
            "features": features(solver),
            "tracks": {track: asdict(result) for track, result in tracks.items()},
            "primal": primal[solver],
        }
        | scores[solver]
        for solver, tracks in results.items()
    }
    return {
        "commit": commits.pop(),
        "time_limit_seconds": TIME_LIMIT_SECONDS,
        "tracks": TRACKS,
        "solvers": summary_solvers,
        "ranking": ranking,
        "tied_with_leader": tied,
        "chosen": chosen,
        "ordering_spread": ordering_spread(solvers, summary_solvers),
    }


def ordering_spread(solvers: list[str], summary_solvers: dict[str, Any]) -> list[dict[str, Any]]:
    """Returns, for each group of two or more solvers that differ only in their ordering, the
    orderings and the least and greatest of each figure over them."""
    groups: dict[Configuration, list[str]] = {}
    for solver in solvers:
        groups.setdefault(replace(configuration(solver), ordering="*"), []).append(solver)
    spreads = []
    for group, members in groups.items():
        if len(members) < 2:
            continue
        figures = {
            "proved_score": [summary_solvers[solver]["proved_score"] for solver in members],
            "par2_score": [summary_solvers[solver]["par2_score"] for solver in members],
        }
        for track in TRACKS:
            for figure in ("proved", "par2"):
                figures[f"{track}_{figure}"] = [summary_solvers[solver]["tracks"][track][figure] for solver in members]
        spreads.append(
            {
                "group": describe(group),
                "solvers": members,
                "orderings": [configuration(solver).ordering for solver in members],
                "range": {name: [min(values), max(values)] for name, values in figures.items()},
            }
        )
    return spreads


def describe(group: Configuration) -> str:
    """Returns the settings of an ordering group that differ from `pbqp.dfs_bab`, such as `edac, hbfs`."""
    default = Configuration()
    parts = [
        ("rii" if name == "rii" else str(value))
        for name, value in asdict(group).items()
        if name != "ordering" and value != getattr(default, name)
    ]
    return ", ".join(parts) or "dfs_bab"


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


def configuration(solver: str) -> Configuration:
    """Returns the settings of `solver`, which must have an entry in CONFIGURATIONS."""
    if solver not in CONFIGURATIONS:
        raise SystemExit(f"{solver} has no entry in CONFIGURATIONS; add one with its settings")
    return CONFIGURATIONS[solver]


def features(solver: str) -> tuple[int, int, int, int, int, int]:
    """Returns the non-default features of `solver` as a key that sorts fewer features first: the
    ranks of its consistency, dead-end elimination, RII, ordering, search strategy and restart
    policy, in that order."""
    config = configuration(solver)
    return (
        CONSISTENCIES.index(config.consistency),
        DEAD_END_ELIMINATIONS.index(config.dee),
        int(config.rii),
        ORDERINGS[config.ordering],
        STRATEGIES.index(config.strategy),
        RESTARTS.index(config.restart),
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
    lines += render_primal(summary)
    if summary["ordering_spread"]:
        header = "| Group | Orderings | " + " | ".join(
            f"{track} proved | {track} PAR2 (s)" for track in summary["tracks"]
        )
        lines += ["", "**Spread across orderings** (least–greatest)", "", header + " | Proved score | PAR2 score (s) |"]
        lines.append("|---|---|" + "---:|" * (2 * len(summary["tracks"]) + 2))
        for spread in summary["ordering_spread"]:
            span = spread["range"]
            cells = [spread["group"], ", ".join(spread["orderings"])]
            for track in summary["tracks"]:
                low, high = span[f"{track}_proved"]
                cells += [f"{low}–{high}", "{:.2f}–{:.2f}".format(*span[f"{track}_par2"])]
            cells += ["{:.4f}–{:.4f}".format(*span["proved_score"]), "{:.2f}–{:.2f}".format(*span["par2_score"])]
            lines.append("| " + " | ".join(cells) + " |")
    return "\n".join(lines)


def render_primal(summary: dict[str, Any]) -> list[str]:
    """Returns the Markdown lines of the anytime figures: per track, a table in ranking order, then
    the excluded instances, the untraced runs and the runs that beat their reference."""
    solvers = summary["solvers"]
    limit = summary["time_limit_seconds"]
    lines = []
    for track in summary["tracks"]:
        lines += [
            "",
            (
                f"**{track}, anytime** (means over the instances with a reference; a run that never reaches it "
                f"counts at {2 * limit} s)"
            ),
            "",
            "| Configuration | Primal integral (s) | Time to reference (s) | Reached |",
            "|---|---:|---:|---:|",
        ]
        notes = []
        for solver in summary["ranking"]:
            result = solvers[solver]["primal"][track]
            integral, time = result["primal_integral"], result["time_to_reference"]
            cells = ["–" if value is None else f"{value:.2f}" for value in (integral, time)]
            lines.append(f"| `{solver}` | {cells[0]} | {cells[1]} | {result['reached']}/{result['instances']} |")
            if result["untraced"]:
                notes.append(f"`{solver}` has no trace for {', '.join(result['untraced'])}.")
            notes += [
                f"`{solver}` found {beat['cost']} on {beat['name']}, below the reference {beat['reference']}."
                for beat in result["beat_reference"]
            ]
        excluded = solvers[summary["ranking"][0]]["primal"][track]["excluded"]
        if excluded:
            notes.insert(0, f"Excluded for lack of a reference: {', '.join(excluded)}.")
        if notes:
            lines += [""] + notes
    return lines


if __name__ == "__main__":
    sys.exit(main())
