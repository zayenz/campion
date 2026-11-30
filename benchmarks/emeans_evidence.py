"""Measures Campion's e-means against Lloyd@25 and mini-batch on SIFT and DEEP subsets, for
`just emeans-evidence`.

Usage: python emeans_evidence.py CAMPION [--dataset sift|deep]... [--rows N] [-k K]
[--epochs T,T,...] [--seeds S] [--minibatch-size B]. CAMPION must be built with
`clustering-experimental`. The recipe runs the script with the optional `emeans`
dependency group; the data and the evaluation come from `emeans_crosscheck.py`.

For each dataset and seed, with uniform seeding, so that every method starts from the
same centres for a seed:

- Lloyd runs at most 25 iterations, Lloyd@25, the paper's baseline;
- e-means runs each epoch budget T, with its batch size and peak step from the scaling
  laws;
- mini-batch runs ⌈T · n / B⌉ batches of B points for each T, the same number of passes
  over the data.

Every run is scored by the nearest-final-centroid SSE of its centroids on the training
rows and on the held-out rows, and its solve time is the run record's
`statistics.elapsed_seconds`. The script prints the environment and one JSON line per run,
with the record's nodes: Lloyd's iterations or the training batches of the others,
then for each dataset a Markdown table of medians over the seeds and the smallest T whose
median training SSE is at most Lloyd@25's, with both wall times.
"""

import argparse
import json
import math
import statistics
from collections.abc import Sequence
from dataclasses import dataclass
from typing import Any

import numpy as np
from emeans_crosscheck import DATASETS, Scores, Subset, campion_kmeans, environment, load_subset, score

LLOYD_ITERATIONS = 25


@dataclass(frozen=True)
class Configuration:
    """A method and its budget: Lloyd@25, or e-means or mini-batch with an epoch budget."""

    method: str
    epochs: float | None = None

    def label(self) -> str:
        return self.method if self.epochs is None else f"{self.method} T = {self.epochs:g}"


LLOYD = Configuration(f"Lloyd@{LLOYD_ITERATIONS}")


@dataclass(frozen=True)
class Run:
    """One run's scores, and for e-means the schedule that its certificate reports."""

    configuration: Configuration
    seed: int
    scores: Scores
    schedule: dict[str, Any] | None = None


def main() -> int:
    parser = argparse.ArgumentParser(description="Measure e-means against Lloyd@25 and mini-batch.")
    parser.add_argument("campion", help="the campion binary, built with clustering-experimental")
    parser.add_argument("--dataset", choices=DATASETS, action="append", dest="datasets")
    parser.add_argument("--rows", type=int, default=100_000, help="training rows, the first of the base file")
    parser.add_argument("-k", type=int, default=4096, help="clusters")
    parser.add_argument(
        "--epochs", type=parse_epoch_grid, default=[1.0, 2.0, 3.0, 5.0], help="epoch budgets, comma-separated"
    )
    parser.add_argument("--seeds", type=int, default=5, help="runs per configuration, with seeds 0 to SEEDS - 1")
    parser.add_argument("--minibatch-size", type=int, default=1024, help="the points in each mini-batch batch")
    args = parser.parse_args()

    print(json.dumps({"environment": environment()}), flush=True)
    for name in args.datasets or list(DATASETS):
        subset = load_subset(name, DATASETS[name], args.rows)
        runs = []
        for seed in range(args.seeds):
            runs += measure_seed(args.campion, subset, args.k, args.epochs, args.minibatch_size, seed)
        print(f"\n{name}: n = {subset.rows}, k = {args.k}, seeds 0-{args.seeds - 1}\n")
        print(summary(runs), flush=True)
    return 0


def parse_epoch_grid(text: str) -> list[float]:
    return [float(epochs) for epochs in text.split(",")]


def measure_seed(
    binary: str, subset: Subset, k: int, epoch_grid: Sequence[float], minibatch_size: int, seed: int
) -> list[Run]:
    """Runs Lloyd@25, then e-means and mini-batch at each epoch budget, with one seed,
    and prints a line for each run."""

    def run(configuration: Configuration, algorithm: str, *flags: str) -> Run:
        record = campion_kmeans(binary, subset, k, algorithm, seed, *flags)
        certificate = record["solution"]["certificate"]
        scores = score(subset, np.array(certificate["centroids"]), record["statistics"]["elapsed_seconds"])
        schedule = certificate["schedule"] if algorithm == "e-means" else None
        result = Run(configuration, seed, scores, schedule)
        line: dict[str, Any] = {
            "dataset": subset.dataset,
            "method": configuration.method,
            "epochs": configuration.epochs,
            "seed": seed,
            "nodes": record["statistics"]["nodes"],
        }
        print(json.dumps(line | scores.fields() | {"schedule": schedule}), flush=True)
        return result

    runs = [run(LLOYD, "lloyd", "--max-iterations", str(LLOYD_ITERATIONS))]
    for epochs in epoch_grid:
        runs.append(run(Configuration("e-means", epochs), "e-means", "--epochs", str(epochs)))
    for epochs in epoch_grid:
        batches = math.ceil(epochs * subset.rows / minibatch_size)
        flags = ["--batch-size", str(minibatch_size), "--max-iterations", str(batches)]
        runs.append(run(Configuration("mini-batch", epochs), "minibatch", *flags))
    return runs


@dataclass(frozen=True)
class Medians:
    """The medians over the seeds of one configuration's runs."""

    training_sse: float
    held_out_sse: float
    seconds: float


def summary(runs: Sequence[Run]) -> str:
    """Returns the Markdown table of every configuration's medians, in the order of the
    runs, and a line on the e-means budget that matches Lloyd@25's training SSE."""
    configurations = list(dict.fromkeys(run.configuration for run in runs))
    medians = {configuration: medians_of(runs, configuration) for configuration in configurations}
    lloyd = medians[LLOYD]
    lines = [
        "| Method | Batch size, peak step | Training SSE | Training SSE / Lloyd@25's | Held-out SSE | Seconds |",
        "| :----- | :-------------------- | -----------: | ------------------------: | -----------: | ------: |",
    ]
    for configuration in configurations:
        median = medians[configuration]
        lines.append(
            f"| {configuration.label()} | {schedule_text(runs, configuration)} | {median.training_sse:.5e} "
            f"| {median.training_sse / lloyd.training_sse:.4f} | {median.held_out_sse:.5e} | {median.seconds:.2f} |"
        )
    matching = [
        configuration
        for configuration in configurations
        if configuration.method == "e-means" and medians[configuration].training_sse <= lloyd.training_sse
    ]
    lines.append("")
    if matching:
        first = min(matching, key=lambda configuration: configuration.epochs or 0.0)
        lines.append(
            f"e-means reaches Lloyd@25's median training SSE at T = {first.epochs:g}, in a median "
            f"{medians[first].seconds:.2f} s against Lloyd@25's {lloyd.seconds:.2f} s."
        )
    else:
        lines.append("No e-means budget measured reaches Lloyd@25's median training SSE.")
    lines.append("SSEs are nearest-final-centroid SSEs on the training rows and on the held-out rows.")
    return "\n".join(lines)


def medians_of(runs: Sequence[Run], configuration: Configuration) -> Medians:
    scores = [run.scores for run in runs if run.configuration == configuration]
    return Medians(
        statistics.median(score.training_sse for score in scores),
        statistics.median(score.held_out_sse for score in scores),
        statistics.median(score.seconds for score in scores),
    )


def schedule_text(runs: Sequence[Run], configuration: Configuration) -> str:
    """Returns the batch size and peak step of an e-means configuration, which depend only
    on n, k, d and T and so are the same for every seed, or an empty cell."""
    schedule = next(run.schedule for run in runs if run.configuration == configuration)
    if schedule is None:
        return ""
    return f"{schedule['batch_size']}, {schedule['peak_step']:.4g}"


if __name__ == "__main__":
    raise SystemExit(main())
