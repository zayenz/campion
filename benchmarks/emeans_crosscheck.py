"""Compares Campion's e-means with Faiss's `NumpyEmeans` on SIFT and DEEP subsets, for
`just crosscheck-emeans`.

Usage: python emeans_crosscheck.py CAMPION [--dataset sift|deep]... [--rows N] [-k K]
[--epochs T] [--seeds S]. CAMPION must be built with `clustering-experimental`. The
recipe runs the script with the optional `emeans` dependency group.

Data. SIFT1M's base and query vectors come from the TEXMEX corpus, whose tarball is
served only over FTP, and DEEP's from the big-ann-benchmarks bucket: its 10M base file,
which is a proper `.fbin` file, unlike a cropped prefix of the 1B file, and its 10K public
queries. `cached` fetches each file into target/bench-cache under campion-bench's name,
its sha256 and its name, and checks it against the pinned sha256. The training rows are
the first `--rows` base vectors, which Campion reads through `--rows`, and the queries are
held out.

Comparison. For each seed, Campion runs e-means with uniform seeding for `--epochs`
epochs, its batch size B and peak step α₀ from the scaling laws, and Faiss runs
`NumpyEmeans` on the same rows with the same T and with B and α₀ taken from Campion's
certificate. Their random draws differ, so the comparison is statistical. The one
measure is `nearest_centroid_sse`, the nearest-final-centroid SSE: each point's squared
distance to its nearest final centroid, summed in `f64` by this script for both
implementations, on the training rows and on the held-out rows. Faiss's `obj`, a
moving-pass objective, and Campion's partition SSE are other quantities and are not
compared.

Tolerance. For each of the two SSEs, the tolerance τ is the larger of the two
implementations' relative seed-to-seed ranges, (max − min) / median over the seeds. A
difference between the medians that exceeds the whole spread of either sample is
systematic rather than noise, so the script exits 1 if |median Campion − median Faiss| /
median Faiss exceeds τ for either SSE.

The script prints the environment as one JSON line, one JSON line per run, and a summary
per dataset. `emeans_evidence.py` imports the data and evaluation helpers from here.
"""

import argparse
import hashlib
import json
import os
import platform
import statistics
import subprocess
import sys
import tarfile
import time
from collections.abc import Callable, Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import faiss
import numpy as np
from faiss.contrib.e_means import NumpyEmeans

CACHE = Path("target/bench-cache")
# Rows of the points that `nearest_centroid_sse` scores at once, which bounds its
# distance matrix to CHUNK_ROWS × k values.
CHUNK_ROWS = 2048


@dataclass(frozen=True)
class Archive:
    """A `.tar.gz` file that holds a pinned file as `member`."""

    url: str
    sha256: str
    member: str


@dataclass(frozen=True)
class PinnedFile:
    """A file and its checksum, fetched from `source` when it is a URL or extracted from it
    when it is an archive."""

    name: str
    sha256: str
    source: str | Archive


@dataclass(frozen=True)
class Dataset:
    base: PinnedFile
    held_out: PinnedFile


SIFT_URL = "ftp://ftp.irisa.fr/local/texmex/corpus/sift.tar.gz"
SIFT_SHA256 = "92f1270c5e3a0cb46b89983e72b0511e4df065c31a9fa0276d8c9b1fca5bc81a"
DEEP_URL = "https://storage.yandexcloud.net/yandex-research/ann-datasets/DEEP"
DATASETS = {
    "sift": Dataset(
        base=PinnedFile(
            name="sift_base.fvecs",
            sha256="21f66e2975057b5728ba56de1c825bac4f4d89d596609ae985741c6242631816",
            source=Archive(SIFT_URL, SIFT_SHA256, "sift/sift_base.fvecs"),
        ),
        held_out=PinnedFile(
            name="sift_query.fvecs",
            sha256="f7fc9be140accdfd64116c2fa2365ecdb69b8f084970c6b0532db5ff79ac8fdc",
            source=Archive(SIFT_URL, SIFT_SHA256, "sift/sift_query.fvecs"),
        ),
    ),
    "deep": Dataset(
        base=PinnedFile(
            name="deep_base.10M.fbin",
            sha256="290b341abc7ba570541e013fd20fd6d38c5873490ef395b512de5ed8dee18ce7",
            source=f"{DEEP_URL}/base.10M.fbin",
        ),
        held_out=PinnedFile(
            name="deep_query.public.10K.fbin",
            sha256="8438fc763f14e0f9741fda15b3e11215aef089ce17d1ad47d53b52a7c9fda5bb",
            source=f"{DEEP_URL}/query.public.10K.fbin",
        ),
    ),
}


@dataclass(frozen=True)
class Subset:
    """The first `rows` base vectors of a dataset, which Campion reads from `path`, and
    its held-out vectors."""

    dataset: str
    path: Path
    training: np.ndarray
    held_out: np.ndarray

    @property
    def rows(self) -> int:
        return len(self.training)


@dataclass(frozen=True)
class Scores:
    """The nearest-final-centroid SSE of one run's centroids on the training and held-out
    rows, and the run's solve time in seconds."""

    training_sse: float
    held_out_sse: float
    seconds: float

    def fields(self) -> dict[str, float]:
        """Returns the scores under the names that the output lines give them."""
        return {
            "nearest_final_centroid_sse_training": self.training_sse,
            "nearest_final_centroid_sse_held_out": self.held_out_sse,
            "seconds": self.seconds,
        }


def main() -> int:
    parser = argparse.ArgumentParser(description="Compare Campion's e-means with Faiss's NumpyEmeans.")
    parser.add_argument("campion", help="the campion binary, built with clustering-experimental")
    parser.add_argument("--dataset", choices=DATASETS, action="append", dest="datasets")
    parser.add_argument("--rows", type=int, default=100_000, help="training rows, the first of the base file")
    parser.add_argument("-k", type=int, default=4096, help="clusters")
    parser.add_argument("--epochs", type=float, default=3.0, help="the epoch budget T")
    parser.add_argument("--seeds", type=int, default=5, help="runs per implementation, with seeds 0 to SEEDS - 1")
    args = parser.parse_args()

    faiss_environment = {"faiss": faiss.__version__, "faiss_threads": faiss.omp_get_max_threads()}
    print(json.dumps({"environment": environment() | faiss_environment}), flush=True)
    within_tolerance = True
    for name in args.datasets or list(DATASETS):
        subset = load_subset(name, DATASETS[name], args.rows)
        campion_runs = []
        faiss_runs = []
        for seed in range(args.seeds):
            campion_scores, faiss_scores = compare_seed(args.campion, subset, args.k, args.epochs, seed)
            campion_runs.append(campion_scores)
            faiss_runs.append(faiss_scores)
        print(f"{name}: n = {subset.rows}, k = {args.k}, T = {args.epochs}, seeds 0-{args.seeds - 1}")
        comparisons = [
            compare_medians(
                "training",
                [scores.training_sse for scores in campion_runs],
                [scores.training_sse for scores in faiss_runs],
            ),
            compare_medians(
                "held-out",
                [scores.held_out_sse for scores in campion_runs],
                [scores.held_out_sse for scores in faiss_runs],
            ),
        ]
        for comparison in comparisons:
            print(comparison.summary(), flush=True)
            within_tolerance = within_tolerance and comparison.is_within_tolerance
    return 0 if within_tolerance else 1


def compare_seed(binary: str, subset: Subset, k: int, epochs: float, seed: int) -> tuple[Scores, Scores]:
    """Runs Campion's and then Faiss's e-means with one seed, with Faiss on Campion's batch
    size and peak step, prints a line for each run and returns their scores."""
    record = campion_kmeans(binary, subset, k, "e-means", seed, "--epochs", str(epochs))
    certificate = record["solution"]["certificate"]
    schedule = certificate["schedule"]
    campion_scores = score(subset, np.array(certificate["centroids"]), record["statistics"]["elapsed_seconds"])

    model = NumpyEmeans(
        subset.training.shape[1],
        k,
        nepochs=epochs,
        batch_size=schedule["batch_size"],
        alpha0=schedule["peak_step"],
        seed=seed,
    )
    start = time.perf_counter()
    centroids, _labels = model.train(subset.training)
    faiss_scores = score(subset, centroids, time.perf_counter() - start)

    for implementation, scores in (("campion", campion_scores), ("faiss", faiss_scores)):
        line = {"dataset": subset.dataset, "implementation": implementation, "seed": seed, "epochs": epochs}
        print(json.dumps(line | schedule | scores.fields()), flush=True)
    return campion_scores, faiss_scores


@dataclass(frozen=True)
class MedianComparison:
    """The medians and relative seed-to-seed ranges of the nearest-final-centroid SSE on
    the `rows`, `training` or `held-out`, for both implementations."""

    rows: str
    campion_median: float
    faiss_median: float
    campion_range: float
    faiss_range: float

    @property
    def tolerance(self) -> float:
        return max(self.campion_range, self.faiss_range)

    @property
    def relative_difference(self) -> float:
        return abs(self.campion_median - self.faiss_median) / self.faiss_median

    @property
    def is_within_tolerance(self) -> bool:
        return self.relative_difference <= self.tolerance

    def summary(self) -> str:
        verdict = "inside" if self.is_within_tolerance else "OUTSIDE"
        return (
            f"  nearest-final-centroid SSE ({self.rows} rows): "
            f"median Campion {self.campion_median:.6e}, median Faiss {self.faiss_median:.6e}, "
            f"difference {self.relative_difference:.4%}; range Campion {self.campion_range:.4%}, "
            f"range Faiss {self.faiss_range:.4%}, tolerance {self.tolerance:.4%}: {verdict}"
        )


def compare_medians(rows: str, campion_values: Sequence[float], faiss_values: Sequence[float]) -> MedianComparison:
    """Compares the two implementations' SSEs on the `rows` over their seeds."""
    return MedianComparison(
        rows,
        statistics.median(campion_values),
        statistics.median(faiss_values),
        relative_range(campion_values),
        relative_range(faiss_values),
    )


def relative_range(values: Sequence[float]) -> float:
    """Returns (max − min) / median of `values`."""
    return (max(values) - min(values)) / statistics.median(values)


def load_subset(name: str, dataset: Dataset, rows: int) -> Subset:
    """Returns the first `rows` base vectors of the dataset and its held-out vectors,
    fetching the files first if the cache lacks them."""
    path = cached(dataset.base)
    training = read_vectors(path, rows)
    if len(training) < rows:
        raise SystemExit(f"{dataset.base.name} has only {len(training)} rows")
    return Subset(name, path, training, read_vectors(cached(dataset.held_out)))


def cached(file: PinnedFile) -> Path:
    """Returns the path of the file in the cache, as campion-bench names it, after
    fetching or extracting it if the cache lacks it. Either way the file has been checked
    against its sha256, and only a checked file reaches its final name."""
    source = file.source

    def write(part: Path) -> None:
        match source:
            case Archive():
                extract(source, part)
            case str():
                fetch(source, part)

    return verified(f"{file.sha256}-{file.name}", file.sha256, write)


def extract(archive: Archive, part: Path) -> None:
    """Writes the archive's member to `part`, after fetching the archive into the cache
    if it lacks it."""
    path = verified(f"{archive.sha256}.tar.gz", archive.sha256, lambda archive_part: fetch(archive.url, archive_part))
    with tarfile.open(path) as tar:
        member = tar.extractfile(archive.member)
        if member is None:
            raise SystemExit(f"{path} has no file {archive.member}")
        with member, part.open("wb") as out:
            while chunk := member.read(1 << 24):
                out.write(chunk)


def verified(file_name: str, sha256: str, write: Callable[[Path], None]) -> Path:
    """Returns the path of `file_name` in the cache after checking it against `sha256`.
    If the cache lacks the file, `write(part)` writes it to a part file first, which is
    renamed once it passes the check."""
    path = CACHE / file_name
    if path.exists():
        actual = digest(path)
        if actual != sha256:
            raise SystemExit(f"cached {path} has sha256 {actual}, not {sha256}")
        return path
    CACHE.mkdir(parents=True, exist_ok=True)
    part = CACHE / f"{file_name}.part"
    write(part)
    actual = digest(part)
    if actual != sha256:
        part.unlink()
        raise SystemExit(f"fetched {file_name} has sha256 {actual}, not {sha256}")
    part.rename(path)
    return path


def fetch(url: str, part: Path) -> None:
    """Fetches `url` into `part` with curl. TEXMEX serves SIFT only over FTP, which
    campion-bench's fetch does not allow."""
    print(f"fetching {url}", file=sys.stderr, flush=True)
    command = ["curl", "--fail", "--location", "--silent", "--show-error", "--proto", "=ftp,http,https"]
    subprocess.run([*command, "--output", str(part), "--url", url], check=True)


def digest(path: Path) -> str:
    sha256 = hashlib.sha256()
    with path.open("rb") as file:
        while chunk := file.read(1 << 24):
            sha256.update(chunk)
    return sha256.hexdigest()


def read_vectors(path: Path, rows: int | None = None) -> np.ndarray:
    """Returns the first `rows` vectors, or all, of an `.fvecs` or `.fbin` file as a
    contiguous `float32` array of shape (rows, d). Both formats are binary, so NumPy reads
    them directly: `.fvecs` is each vector's dimension as an int32 and then its float32
    components, and `.fbin` the count and dimension as int32 and then the float32
    components of every vector."""
    if path.suffix == ".fvecs":
        words = np.memmap(path, dtype=np.int32, mode="r")
        dimension = int(words[0])
        if len(words) % (dimension + 1) != 0:
            raise SystemExit(f"{path} is not a whole number of {dimension}-dimensional vectors")
        vectors = words.reshape(-1, dimension + 1)[:rows]
        if np.any(vectors[:, 0] != dimension):
            raise SystemExit(f"{path} has vectors of more than one dimension")
        return np.ascontiguousarray(vectors[:, 1:]).view(np.float32)
    if path.suffix == ".fbin":
        count, dimension = (int(word) for word in np.fromfile(path, dtype=np.int32, count=2))
        if path.stat().st_size != 8 + 4 * count * dimension:
            raise SystemExit(f"{path} does not hold the {count} × {dimension} components of its header")
        vectors = np.memmap(path, dtype=np.float32, mode="r", offset=8, shape=(count, dimension))
        return np.ascontiguousarray(vectors[:rows])
    raise SystemExit(f"{path} is neither .fvecs nor .fbin")


def campion_kmeans(binary: str, subset: Subset, k: int, algorithm: str, seed: int, *flags: str) -> dict[str, Any]:
    """Runs `campion clustering kmeans` on the subset's rows with uniform seeding and
    returns its run record."""
    command = [binary, "clustering", "kmeans", str(subset.path), "--rows", str(subset.rows), "-k", str(k)]
    command += ["--algorithm", algorithm, "--seeding", "uniform", "--seed", str(seed), "--json", *flags]
    result = subprocess.run(command, check=False, capture_output=True, text=True)
    if result.returncode != 0:
        raise RuntimeError(f"{' '.join(command)} failed: {result.stderr.strip()}")
    return json.loads(result.stdout)


def score(subset: Subset, centroids: np.ndarray, seconds: float) -> Scores:
    """Scores the centroids on the subset's training and held-out rows."""
    return Scores(
        nearest_centroid_sse(subset.training, centroids), nearest_centroid_sse(subset.held_out, centroids), seconds
    )


def nearest_centroid_sse(points: np.ndarray, centroids: np.ndarray) -> float:
    """Returns the sum over the points of the squared distance to the nearest centroid, in
    `f64`. Each point's nearest centroid is the argmin of ‖c‖² − 2x·c, and its distance
    is then recomputed exactly as ‖x − c‖², so cancellation in the expansion cannot make a
    distance negative or inexact."""
    centres = centroids.astype(np.float64)
    centre_norms = np.einsum("ij,ij->i", centres, centres)
    total = 0.0
    for start in range(0, len(points), CHUNK_ROWS):
        chunk = points[start : start + CHUNK_ROWS].astype(np.float64)
        nearest = np.argmin(centre_norms - 2.0 * (chunk @ centres.T), axis=1)
        total += float(np.sum((chunk - centres[nearest]) ** 2))
    return total


def environment() -> dict[str, Any]:
    """Returns the commit, whether the checkout has uncommitted changes, and the machine
    the measurements ran on, including its load when they started."""
    commit = subprocess.run(["git", "rev-parse", "HEAD"], check=True, capture_output=True, text=True).stdout.strip()
    status = subprocess.run(["git", "status", "--porcelain"], check=True, capture_output=True, text=True).stdout
    return {
        "commit": commit,
        "dirty": bool(status.strip()),
        "machine": platform.machine(),
        "cpu": cpu_model(),
        "cores": os.cpu_count(),
        "memory_bytes": os.sysconf("SC_PAGE_SIZE") * os.sysconf("SC_PHYS_PAGES"),
        "load_average": os.getloadavg(),
        "rayon_threads": os.environ.get("RAYON_NUM_THREADS", "all cores"),
        "omp_threads": os.environ.get("OMP_NUM_THREADS", "all cores"),
        "numpy": np.__version__,
    }


def cpu_model() -> str:
    if platform.system() == "Darwin":
        command = ["sysctl", "-n", "machdep.cpu.brand_string"]
        return subprocess.run(command, check=True, capture_output=True, text=True).stdout.strip()
    for line in Path("/proc/cpuinfo").read_text().splitlines():
        if line.startswith("model name"):
            return line.split(":", 1)[1].strip()
    return platform.processor()


if __name__ == "__main__":
    raise SystemExit(main())
