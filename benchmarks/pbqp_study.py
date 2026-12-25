#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Runs PBQP configurations over both benchmark tracks and ranks them: exact configurations by the
brief's rule, and standalone heuristics by their anytime figures.

This is the measurement that picks the default exact configuration in S5a, the parallel
configuration in S3 and the primal configurations in S4 (D14 and D17, BAB integration, in the
brief of .zdev/pbqp). The pairwise track is
benchmarks/pbqp-gap.toml, benchmarks/pbqp-dfs-bab.toml and benchmarks/pbqp-mid.toml; the
compiler track is benchmarks/pbqp-compiler.toml.

A solver is a configuration id, or for a parallel configuration ID@THREADS, such as
`pbqp.portfolio@4`, which runs the id on that many threads.

Usage:

    pbqp_study.py run BENCH OUT SOLVER...
    pbqp_study.py summarize OUT SOLVER... [--save PATH]

`run` derives one manifest per solver and track manifest under OUT/manifests/SOLVER, the
same file with its `solver` line replaced, and for a parallel solver each entry given its
thread count, so each run still names one solver per manifest (ADR 0009). It runs them one
after another with the campion-bench binary BENCH and writes OUT/SOLVER/STEM.jsonl and
STEM.err, and the peak resident set size of that campion-bench process to STEM.rss.json. It
refuses to overwrite earlier output, and stops when campion-bench fails or a result
contradicts a known value.

`summarize` reads those records and computes, for each solver and track, the instances
proved (optimal or infeasible), PAR2, the mean of each run's seconds when it proved its
result and twice the time limit otherwise, the time to optimality, the seconds summed over the
instances that every exact solver given proves, and the peak resident set size over the track's
manifests. The solver's score averages the two tracks, so
each weighs the same however many instances it holds. It ranks solvers by proved score,
then by PAR2 score. Under an equal proved score, a PAR2 score less than 1% above the best
counts as a tie, and a tie goes to the solver with fewer non-default features, compared in
this order: consistency (AC* before FDAC before EDAC, each before its variant with the
alternating DAC root, then EDAC with VAC at the root, then to a depth limit), dead-end elimination (off before restricted before restricted with the
root's every-pair pass), RII (off before the root's first propagation only before every search
node), ordering (LLVM's rule before the others, which
rank alike), search strategy (DFS before HBFS before the portfolio before parallel HBFS before
deterministic parallel HBFS), restart policy (none before Luby), primal component (none
before a local-search seed before primal workers), bucket elimination at the root and
decomposition during search (each off before on). A portfolio has every feature of the workers
it runs. Among tied solvers with equal features, the lower PAR2 score wins. Each solver's
features, thread count, worker list and deterministic k come from its entry in CONFIGURATIONS,
which every solver the study summarises needs. Standalone heuristics, marked there as such,
prove nothing as a rule, so this ranking leaves them out. Solvers whose entries
differ only in their ordering form a group, and the summary reports each group's spread across
its orderings. It prints Markdown tables and writes the figures as JSON, to OUT/summary.json
unless given --save.

Beside the ranking, which they do not change, `summarize` reports for each solver and track the
mean primal integral and the mean time to the reference, with the number of runs that reached
it, from each run's anytime trace and its entry's `known` value, as benchmarks/pbqp_primal.py
defines them. It lists the instances excluded for lack of a reference and the runs that beat
their reference. Each solver's primal score and time score average its two tracks' figures, and
a second ranking orders every solver by primal score, then time score; its first standalone
heuristic is the chosen heuristic. That table records each solver's seed, beam width, fixed
budgets and workers beside its scores.

`just pbqp-study ARGS` builds campion-bench in release and runs this script.
"""

import argparse
import json
import os
import re
import subprocess
import sys
import tomllib
from collections.abc import Iterable, Mapping
from dataclasses import asdict, dataclass, replace
from pathlib import Path
from typing import Any

from pbqp_primal import primal_result, run_record

TRACKS = {
    "pairwise": ["benchmarks/pbqp-gap.toml", "benchmarks/pbqp-dfs-bab.toml", "benchmarks/pbqp-mid.toml"],
    "compiler": ["benchmarks/pbqp-compiler.toml"],
}
TIME_LIMIT_SECONDS = 60
SOLVER_LINE = re.compile(r'^solver = "[^"]*"$', re.MULTILINE)
INSTANCE_HEADER = re.compile(r"^\[\[instance\]\]$", re.MULTILINE)
CONTRADICTION_EXIT = 3
# Less than this fraction above the best PAR2 score, solvers with the same proved score tie.
TIE_MARGIN = 0.01


@dataclass(frozen=True)
class Configuration:
    """The settings of an exact configuration that the tie-break compares, each a value from the
    matching rank list below, defaulting to those of `pbqp.dfs_bab`, and the run settings recorded
    beside them. Every configuration uses binary branching and the `pbqp.rn_llvm` seed, except
    where a portfolio's workers say otherwise; EDAC has a budget of 10,000 repairs.

    A parallel configuration runs on `threads` threads. `workers` lists what runs on them, one
    worker per thread in the text form of `exact::Portfolio`, and `k` is the number of tasks per
    round of deterministic parallel HBFS.

    A standalone heuristic has `heuristic` set and no tie-break settings of its own. `seed` and
    `width` are the seed and beam width that its run records, and `budget` describes the fixed
    budgets and settings inside a solver that its record does not show."""

    consistency: str = "ac"
    dee: str = "off"
    rii: str = "off"
    bucket_elimination: bool = False
    dds: bool = False
    ordering: str = "llvm"
    strategy: str = "dfs"
    restart: str = "none"
    primal: str = "none"
    threads: int = 1
    workers: tuple[str, ...] = ()
    k: int | None = None
    heuristic: bool = False
    seed: int | None = None
    width: int | None = None
    budget: str | None = None

    @property
    def is_parallel(self) -> bool:
        return self.strategy in PARALLEL_STRATEGIES


# Each list ranks a setting's values from the default; a value's rank is its index.
# `edac_lap` is EDAC with the LAP clique bound, a global bound beyond the consistencies.
CONSISTENCIES = ["ac", "fdac", "fdac_alt", "edac", "edac_alt", "vac_root", "vac", "edac_lap"]
# `subst` is improving-substitution pruning at the root, which removes sets of options that no single
# DEE witness dominates.
DEAD_END_ELIMINATIONS = ["off", "dee", "dee_sns", "subst"]
# RII in the root's first propagation only is a smaller change from the default than RII at every node.
RIIS = ["off", "root", "search"]
# How an ordering group's description names each RII setting other than off.
RII_LABELS = {"root": "rii_root", "search": "rii"}
ORDERINGS = {"llvm": 0, "ratio": 1, "max_degree": 1, "wdeg": 1}
STRATEGIES = ["dfs", "hbfs", "portfolio", "phbfs", "dhbfs"]
PARALLEL_STRATEGIES = {"portfolio", "phbfs", "dhbfs"}
RESTARTS = ["none", "luby"]
PRIMAL_COMPONENTS = ["none", "seed", "workers"]

WDEG_EDAC = Configuration(consistency="edac", ordering="wdeg")
# The sequential exact configurations the study can rank, by id; see `exact::Config::NAMED`.
CONFIGURATIONS = {
    "pbqp.dfs_bab": Configuration(),
    "pbqp.dfs_bab_rii": Configuration(rii="search"),
    "pbqp.dfs_bab_ratio": Configuration(ordering="ratio"),
    "pbqp.dfs_bab_max_degree": Configuration(ordering="max_degree"),
    "pbqp.dfs_bab_wdeg": Configuration(ordering="wdeg"),
    "pbqp.dfs_bab_fdac": Configuration(consistency="fdac"),
    "pbqp.dfs_bab_edac": Configuration(consistency="edac"),
    "pbqp.dfs_bab_max_degree_edac": Configuration(consistency="edac", ordering="max_degree"),
    "pbqp.dfs_bab_wdeg_fdac": Configuration(consistency="fdac", ordering="wdeg"),
    "pbqp.dfs_bab_wdeg_edac": WDEG_EDAC,
    "pbqp.dfs_bab_wdeg_fdac_rii": Configuration(consistency="fdac", ordering="wdeg", rii="search"),
    "pbqp.dfs_bab_wdeg_edac_rii": replace(WDEG_EDAC, rii="search"),
    "pbqp.dfs_bab_wdeg_edac_rii_root": replace(WDEG_EDAC, rii="root"),
    "pbqp.dfs_bab_wdeg_fdac_alt": Configuration(consistency="fdac_alt", ordering="wdeg"),
    "pbqp.dfs_bab_wdeg_edac_alt": replace(WDEG_EDAC, consistency="edac_alt"),
    "pbqp.dfs_bab_wdeg_edac_dee": replace(WDEG_EDAC, dee="dee"),
    "pbqp.dfs_bab_wdeg_edac_dee_sns": replace(WDEG_EDAC, dee="dee_sns"),
    "pbqp.dfs_bab_wdeg_vac_root": replace(WDEG_EDAC, consistency="vac_root"),
    "pbqp.dfs_bab_wdeg_vac": replace(WDEG_EDAC, consistency="vac"),
    "pbqp.dfs_bab_wdeg_edac_lap": replace(WDEG_EDAC, consistency="edac_lap"),
    "pbqp.dfs_bab_wdeg_edac_subst": replace(WDEG_EDAC, dee="subst"),
    "pbqp.dfs_bab_wdeg_edac_be": replace(WDEG_EDAC, bucket_elimination=True),
    "pbqp.dfs_bab_wdeg_edac_dds": replace(WDEG_EDAC, dds=True),
    "pbqp.dfs_bab_edac_luby": Configuration(consistency="edac", restart="luby"),
    "pbqp.dfs_bab_max_degree_edac_luby": Configuration(consistency="edac", ordering="max_degree", restart="luby"),
    "pbqp.dfs_bab_wdeg_edac_luby": replace(WDEG_EDAC, restart="luby"),
    "pbqp.hbfs_edac": Configuration(consistency="edac", strategy="hbfs"),
    "pbqp.hbfs_max_degree_edac": Configuration(consistency="edac", ordering="max_degree", strategy="hbfs"),
    "pbqp.hbfs_wdeg_edac": replace(WDEG_EDAC, strategy="hbfs"),
    "pbqp.dfs_bab_wdeg_edac_ls": replace(
        WDEG_EDAC, primal="seed", budget="descent improves the RN seed within 10,000 moves, seed 0"
    ),
}

# The standalone heuristics of S4, with the defaults of campion-bench's entries without options.
LNS_BUDGET = "no node cap; k from 4 (Add1, Jump), discrepancy limit from 1 (Mult2)"
HEURISTICS = {
    "pbqp.rn_llvm": Configuration(heuristic=True, budget="one pass"),
    "pbqp.rn_beam": Configuration(heuristic=True, width=16, budget="one pass"),
    "pbqp.ls_descent": Configuration(heuristic=True, seed=0, budget="no move cap; restarts until the limit"),
    "pbqp.ls_tabu": Configuration(heuristic=True, seed=0, budget="no move cap; TabuCol tenure"),
    "pbqp.lns": Configuration(heuristic=True, seed=0, budget=LNS_BUDGET),
    "pbqp.fusion": Configuration(
        heuristic=True,
        seed=0,
        budget=(
            "pool of 8; 1,000 nodes per fusion; sources: RN, descent and tabu (10,000 moves each), "
            "beam RN (width 4); stops after 32 unimproved refills"
        ),
    ),
}
CONFIGURATIONS |= HEURISTICS

THREAD_COUNTS = [1, 2, 4, 8]
# The workers of `exact::Portfolio::default`, as campion-bench prints them; a thread count runs a prefix.
PORTFOLIO_WORKERS = (
    "pbqp.dfs_bab_wdeg_edac",
    "pbqp.hbfs_wdeg_edac(seed=pbqp.rn_early_llvm)",
    "pbqp.dfs_bab_wdeg_edac_luby(seed=pbqp.rn_early_ratio)",
    "pbqp.dfs_bab_wdeg_fdac(seed=none)",
    "pbqp.dfs_bab_wdeg_edac_rii(seed=none)",
    "pbqp.dfs_bab_edac(seed=none)",
    "pbqp.dfs_bab_wdeg_edac(seed=none,strategy=luby:1000)",
    "pbqp.hbfs_wdeg_edac(seed=none,branching=dway)",
)
# The portfolio's features at each thread count: the third worker restarts and the fifth runs RII.
PORTFOLIO_FEATURES = {
    1: WDEG_EDAC,
    2: WDEG_EDAC,
    4: replace(WDEG_EDAC, restart="luby"),
    8: replace(WDEG_EDAC, restart="luby", rii="search"),
}
# The workers of `exact::Portfolio::primal`, as campion-bench prints them: one exact worker and
# three primal workers, each primal worker with seed 0.
PRIMAL_PORTFOLIO_WORKERS = ("pbqp.dfs_bab_wdeg_edac", "pbqp.lns", "pbqp.ls_descent", "pbqp.fusion")
# The whole portfolio that a portfolio id's run records, whatever its thread count. The default
# portfolio shares closed regions, which it prints as a prefix.
PORTFOLIO_LISTS = {
    "pbqp.portfolio": "share=on; " + ", ".join(PORTFOLIO_WORKERS),
    "pbqp.portfolio_primal": ", ".join(PRIMAL_PORTFOLIO_WORKERS),
}
# Deterministic parallel HBFS runs `pbqp.dhbfs_wdeg_edac`'s fixed number of tasks per round.
DHBFS_TASKS = 8


def parallel_configurations() -> dict[str, Configuration]:
    """Returns the portfolio, parallel HBFS and deterministic parallel HBFS at each thread count."""
    configurations = {}
    for threads in THREAD_COUNTS:
        hbfs_workers = ("pbqp.hbfs_wdeg_edac",) * threads
        configurations[f"pbqp.portfolio@{threads}"] = replace(
            PORTFOLIO_FEATURES[threads], strategy="portfolio", threads=threads, workers=PORTFOLIO_WORKERS[:threads]
        )
        configurations[f"pbqp.phbfs_wdeg_edac@{threads}"] = replace(
            WDEG_EDAC, strategy="phbfs", threads=threads, workers=hbfs_workers
        )
        configurations[f"pbqp.dhbfs_wdeg_edac@{threads}"] = replace(
            WDEG_EDAC, strategy="dhbfs", threads=threads, workers=hbfs_workers, k=DHBFS_TASKS
        )
    return configurations


CONFIGURATIONS |= parallel_configurations()
CONFIGURATIONS["pbqp.portfolio_primal@4"] = replace(
    WDEG_EDAC, strategy="portfolio", primal="workers", threads=4, workers=PRIMAL_PORTFOLIO_WORKERS
)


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
    """Runs campion-bench with `solver` on every track manifest, one manifest at a time, and records
    each run's peak resident set size."""
    config = configuration(solver)
    for manifest in (Path(path) for paths in TRACKS.values() for path in paths):
        records = out / solver / f"{manifest.stem}.jsonl"
        if records.exists():
            raise SystemExit(f"{records} exists; remove it or choose another output directory")
        derived = out / "manifests" / solver / manifest.name
        derived.parent.mkdir(parents=True, exist_ok=True)
        derived.write_text(derive_manifest(manifest.read_text(), solver, config, manifest))
        records.parent.mkdir(parents=True, exist_ok=True)
        print(f"{solver}: {manifest}", file=sys.stderr, flush=True)
        with records.open("w") as stdout, records.with_suffix(".err").open("w") as stderr:
            process = subprocess.Popen([bench, str(derived)], stdout=stdout, stderr=stderr)
            # wait4 reaps the process and returns its own resource usage, so Popen must not wait again.
            _, wait_status, usage = os.wait4(process.pid, 0)
            status = process.returncode = os.waitstatus_to_exitcode(wait_status)
        # ru_maxrss is in bytes on macOS and in kilobytes on Linux.
        peak_rss_bytes = usage.ru_maxrss if sys.platform == "darwin" else usage.ru_maxrss * 1024
        records.with_suffix(".rss.json").write_text(json.dumps({"peak_rss_bytes": peak_rss_bytes}) + "\n")
        if status == CONTRADICTION_EXIT:
            raise SystemExit(f"{solver} contradicts a known value on {manifest}; see {records.with_suffix('.err')}")
        if status != 0:
            raise SystemExit(f"campion-bench failed with {status} on {derived}; see {records.with_suffix('.err')}")


def derive_manifest(text: str, solver: str, config: Configuration, manifest: Path) -> str:
    """Returns the manifest text with its one top-level `solver` line naming the id of `solver`, and
    for a parallel configuration each entry given its thread count."""
    if len(SOLVER_LINE.findall(text)) != 1:
        raise SystemExit(f"{manifest} must have exactly one `solver = ...` line")
    text = SOLVER_LINE.sub(f'solver = "{solver_id(solver)}"', text)
    if config.is_parallel:
        text = INSTANCE_HEADER.sub(f"[[instance]]\noptions = {{ threads = {config.threads} }}", text)
    return text


def solver_id(solver: str) -> str:
    """Returns the configuration id that `solver` runs, without its thread count."""
    return solver.partition("@")[0]


@dataclass
class TrackResult:
    instances: int
    proved: int
    par2: float
    nodes: int
    # Seconds summed over the instances that every summarised exact solver proves.
    common_seconds: float
    # The largest peak resident set size of the track's campion-bench runs; None for records without it.
    peak_rss_bytes: int | None

    @property
    def proved_fraction(self) -> float:
        return self.proved / self.instances


def summarize(out: Path, solvers: list[str]) -> dict[str, Any]:
    """Returns each solver's per-track results and scores, the ranking of the exact solvers and the
    chosen one, the primal ranking of every solver and the chosen heuristic, and the commit."""
    commits = set()
    records: dict[str, dict[str, dict[str, dict[str, Any]]]] = {}
    for solver in solvers:
        records[solver] = {}
        for track, manifests in TRACKS.items():
            # Keyed by manifest and entry name, since names are unique only within a manifest.
            records[solver][track] = {
                f"{Path(manifest).stem}/{record['name']}": record
                for manifest in manifests
                for record in load_records(out, solver, Path(manifest))
            }
            commits |= {(record["commit"] or {}).get("id") for record in records[solver][track].values()}
    if len(commits) != 1:
        raise SystemExit(f"the records come from more than one commit: {sorted(map(str, commits))}")
    # Heuristics prove nothing as a rule, so the common instances are those of the exact solvers.
    exact = [solver for solver in solvers if not configuration(solver).heuristic]
    common = {
        track: set.intersection(
            *(
                {key for key, record in records[solver][track].items() if is_proved(record)}
                for solver in exact or solvers
            )
        )
        for track in TRACKS
    }
    results = {
        solver: {
            track: track_result(records[solver][track], common[track], peak_rss(out, solver, manifests))
            for track, manifests in TRACKS.items()
        }
        for solver in solvers
    }
    primal = {
        solver: {
            track: asdict(primal_result(list(records[solver][track].values()), TIME_LIMIT_SECONDS)) for track in TRACKS
        }
        for solver in solvers
    }

    scores = {
        solver: {
            "proved_score": mean(result.proved_fraction for result in tracks.values()),
            "par2_score": mean(result.par2 for result in tracks.values()),
        }
        for solver, tracks in results.items()
    }
    primal_scores = {
        solver: {
            "primal_score": mean_or_none(primal[solver][track]["primal_integral"] for track in TRACKS),
            "time_score": mean_or_none(primal[solver][track]["time_to_reference"] for track in TRACKS),
        }
        for solver in solvers
    }
    ranking = sorted(exact, key=lambda solver: (-scores[solver]["proved_score"], scores[solver]["par2_score"]))
    tied = tied_with_leader(ranking, scores) if ranking else []
    chosen = min(tied, key=lambda solver: (features(solver), scores[solver]["par2_score"])) if tied else None
    primal_ranking = sorted(solvers, key=lambda solver: primal_key(primal_scores[solver]))
    summary_solvers = {
        solver: {
            "configuration": asdict(configuration(solver)),
            "features": None if configuration(solver).heuristic else features(solver),
            "tracks": {track: asdict(result) for track, result in tracks.items()},
            "primal": primal[solver],
        }
        | scores[solver]
        | primal_scores[solver]
        for solver, tracks in results.items()
    }
    return {
        "commit": commits.pop(),
        "time_limit_seconds": TIME_LIMIT_SECONDS,
        "tracks": TRACKS,
        "common_instances": {track: len(keys) for track, keys in common.items()},
        "solvers": summary_solvers,
        "ranking": ranking,
        "tied_with_leader": tied,
        "chosen": chosen,
        "primal_ranking": primal_ranking,
        "chosen_heuristic": next((solver for solver in primal_ranking if configuration(solver).heuristic), None),
        "ordering_spread": ordering_spread(solvers, summary_solvers),
    }


def primal_key(scores: Mapping[str, float | None]) -> tuple[bool, float, float]:
    """Returns the key that orders solvers by primal score, then time score, lower first; a solver
    without a score, for want of a trace, sorts last."""
    primal, time = scores["primal_score"], scores["time_score"]
    return (primal is None, primal or 0.0, time or 0.0)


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
        (RII_LABELS[value] if name == "rii" else str(value))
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
    config = configuration(solver)
    expected = expected_run_configuration(solver)
    for record in records:
        try:
            run = run_record(record)
        except ValueError as error:
            raise SystemExit(f"{path}: {error}") from error
        if (
            run["solver"]["id"] != solver_id(solver)
            or run["solver"]["configuration"] != expected
            or run["solver"]["seed"] != config.seed
            or run["limits"]["time_seconds"] != TIME_LIMIT_SECONDS
        ):
            raise SystemExit(f"{path}: {record['name']} did not run {solver} at {TIME_LIMIT_SECONDS} s")
    return records


def expected_run_configuration(solver: str) -> dict[str, str]:
    """Returns the configuration that campion-bench records for a run of `solver`: none for a sequential
    configuration, the width for beam RN, the thread count for a parallel configuration, and the whole
    worker list of its id for a portfolio or the tasks per round for deterministic parallel HBFS."""
    config = configuration(solver)
    expected = {} if config.width is None else {"width": str(config.width)}
    if not config.is_parallel:
        return expected
    expected["threads"] = str(config.threads)
    if config.strategy == "portfolio":
        expected["workers"] = PORTFOLIO_LISTS[solver_id(solver)]
    if config.k is not None:
        expected["tasks"] = str(config.k)
    return expected


def is_proved(record: dict[str, Any]) -> bool:
    return record["run"]["status"] in ("optimal", "infeasible")


def peak_rss(out: Path, solver: str, manifests: list[str]) -> int | None:
    """Returns the largest peak resident set size that `run` recorded for `solver` on `manifests`, or None
    when one is missing, as for records from before it recorded them."""
    paths = [out / solver / f"{Path(manifest).stem}.rss.json" for manifest in manifests]
    if not all(path.exists() for path in paths):
        return None
    return max(json.loads(path.read_text())["peak_rss_bytes"] for path in paths)


def track_result(records: dict[str, dict[str, Any]], common: set[str], peak_rss_bytes: int | None) -> TrackResult:
    """Returns the figures of one solver's records on one track, keyed by instance; `common` holds the
    keys that every summarised solver proves."""
    seconds = {
        key: record["run"]["statistics"]["elapsed_seconds"] if is_proved(record) else 2 * TIME_LIMIT_SECONDS
        for key, record in records.items()
    }
    return TrackResult(
        instances=len(records),
        proved=sum(is_proved(record) for record in records.values()),
        par2=mean(seconds.values()),
        nodes=sum(record["run"]["statistics"]["nodes"] for record in records.values()),
        common_seconds=sum(seconds[key] for key in common),
        peak_rss_bytes=peak_rss_bytes,
    )


def configuration(solver: str) -> Configuration:
    """Returns the settings of `solver`, which must have an entry in CONFIGURATIONS."""
    if solver not in CONFIGURATIONS:
        raise SystemExit(f"{solver} has no entry in CONFIGURATIONS; add one with its settings")
    return CONFIGURATIONS[solver]


def features(solver: str) -> tuple[int, int, int, int, int, int, int, int, int]:
    """Returns the non-default features of the exact configuration `solver` as a key that sorts fewer
    features first: the ranks of its consistency, dead-end elimination, RII, ordering, search
    strategy, restart policy and primal component, whether it runs bucket elimination at the root,
    and whether it decomposes into components during search, in that order."""
    config = configuration(solver)
    if config.heuristic:
        raise SystemExit(f"{solver} is a standalone heuristic; the tie-break ranks exact configurations")
    return (
        CONSISTENCIES.index(config.consistency),
        DEAD_END_ELIMINATIONS.index(config.dee),
        RIIS.index(config.rii),
        ORDERINGS[config.ordering],
        STRATEGIES.index(config.strategy),
        RESTARTS.index(config.restart),
        PRIMAL_COMPONENTS.index(config.primal),
        int(config.bucket_elimination),
        int(config.dds),
    )


def mean(values: Iterable[float]) -> float:
    items = list(values)
    return sum(items) / len(items)


def mean_or_none(values: Iterable[float | None]) -> float | None:
    """Returns the mean of `values`, or None when one of them is None."""
    items = list(values)
    present = [value for value in items if value is not None]
    return mean(present) if len(present) == len(items) else None


def render(summary: dict[str, Any]) -> str:
    """Returns the summary as Markdown: one table per track, the ranking of the exact solvers, then the
    anytime figures."""
    solvers = summary["solvers"]
    # The exact solvers in ranking order, then the heuristics in primal order.
    listed = summary["ranking"] + [solver for solver in summary["primal_ranking"] if solver not in summary["ranking"]]
    lines = [f"Commit `{summary['commit']}`, {summary['time_limit_seconds']} s per run.", ""]
    for track in summary["tracks"]:
        common = summary["common_instances"][track]
        lines += [
            f"**{track}**",
            "",
            f"| Configuration | Threads | Proved | PAR2 (s) | Seconds on the {common} proved by all exact | Nodes | Peak RSS (MB) |",
            "|---|---:|---:|---:|---:|---:|---:|",
        ]
        for solver in listed:
            result = solvers[solver]["tracks"][track]
            rss = result["peak_rss_bytes"]
            lines.append(
                f"| `{solver}` | {solvers[solver]['configuration']['threads']} "
                f"| {result['proved']}/{result['instances']} | {result['par2']:.2f} | {result['common_seconds']:.2f} "
                f"| {result['nodes']:,} | {'–' if rss is None else f'{rss / 1e6:.0f}'} |"
            )
        lines.append("")
    if summary["ranking"]:
        lines += render_ranking(summary)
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


def render_ranking(summary: dict[str, Any]) -> list[str]:
    """Returns the Markdown lines of the ranking of the exact solvers by the brief's rule."""
    solvers = summary["solvers"]
    best = solvers[summary["ranking"][0]]["par2_score"]
    lines = [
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
    return lines


def render_primal(summary: dict[str, Any]) -> list[str]:
    """Returns the Markdown lines of the anytime figures: per track, a table in primal order, then
    the excluded instances, the untraced runs and the runs that beat their reference; last, the
    primal ranking with each solver's settings."""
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
        for solver in summary["primal_ranking"]:
            result = solvers[solver]["primal"][track]
            integral, time = result["primal_integral"], result["time_to_reference"]
            cells = ["–" if value is None else f"{value:.4f}" for value in (integral, time)]
            lines.append(f"| `{solver}` | {cells[0]} | {cells[1]} | {result['reached']}/{result['instances']} |")
            if result["untraced"]:
                notes.append(f"`{solver}` has no trace for {', '.join(result['untraced'])}.")
            notes += [
                f"`{solver}` found {beat['cost']} on {beat['name']}, below the reference {beat['reference']}."
                for beat in result["beat_reference"]
            ]
        excluded = solvers[summary["primal_ranking"][0]]["primal"][track]["excluded"]
        if excluded:
            notes.insert(0, f"Excluded for lack of a reference: {', '.join(excluded)}.")
        if notes:
            lines += [""] + notes
    return lines + render_primal_ranking(summary)


def render_primal_ranking(summary: dict[str, Any]) -> list[str]:
    """Returns the Markdown lines of the primal ranking, with each solver's seed, width, budget and workers."""
    lines = [
        "",
        "**Primal ranking** (scores average the tracks)",
        "",
        "| Rank | Configuration | Primal score (s) | Time score (s) | Seed | Width | Budget | Workers |",
        "|---:|---|---:|---:|---:|---:|---|---|",
    ]
    for rank, solver in enumerate(summary["primal_ranking"], start=1):
        scores = summary["solvers"][solver]
        config = scores["configuration"]
        cells = [
            str(rank),
            f"`{solver}`",
            *("–" if scores[name] is None else f"{scores[name]:.4f}" for name in ("primal_score", "time_score")),
            *("–" if config[name] is None else str(config[name]) for name in ("seed", "width", "budget")),
            ", ".join(config["workers"]) or "–",
        ]
        lines.append("| " + " | ".join(cells) + " |")
    heuristic = summary["chosen_heuristic"]
    if heuristic is not None:
        lines += ["", f"Chosen heuristic: `{heuristic}`."]
    return lines


if __name__ == "__main__":
    sys.exit(main())
