#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Dumps PBQP graphs from LLVM's register allocator over pinned open-source programs.

Usage: pbqp_llvm_corpus.py CAMPION SPEC. `just pbqp-llvm-corpus` builds campion and runs
it on benchmarks/pbqp-llvm-corpus.toml, which pins every input. The script:

1. downloads each archive of the spec into target/pbqp-corpus/downloads and checks its
   sha256;
2. builds `clang` and `llc` from the pinned LLVM in target/pbqp-corpus/llvm-build, a
   Release build with assertions, which has the `-pbqp-dump-graphs` option;
3. deletes target/pbqp-corpus/run and rebuilds everything in it from the archives:
   musl's headers for each target, the program sources, every compilation and dump,
   the corpus and its manifest.

Downloads and the LLVM build are the only state kept between runs. The LLVM build is
redone when the LLVM archive or its CMake options change. Programs that share an archive,
such as those from the LLVM test-suite, share one unpacked copy of it; the spec's
comments say which test-suite programs are taken and why the others are left out.

Every translation unit of every program is compiled for every target in two steps.
Clang emits optimised IR, and llc allocates its registers with `-regalloc=pbqp
-pbqp-dump-graphs`, which writes one graph per function and allocation round, named
after the module, the function and the round. llc runs in a directory of its own for
each translation unit and reads its IR as `module.ll`, so the dump names hold no paths
and parallel jobs cannot collide.

Each dump gets the stable identity `TARGET/PROGRAM/SOURCE/FUNCTION.ROUND`, such as
`x86_64-unknown-linux-musl/zlib/deflate.c/deflate_slow.0`, where SOURCE is relative to
the program's directory. A dump is accepted when `campion pbqp solve --algorithm
rn-llvm` reads it and finds a solution, and when no dump earlier in identity order has
the same content. Every other dump is rejected with
its reason. The run fails if no dump is accepted, or if any compilation fails.

The run writes target/pbqp-corpus/run/corpus, which holds:

- `graphs/IDENTITY.pbqpgraph` for each accepted graph;
- `licences/PROGRAM/FILE`, each program's licence texts;
- `manifest.json`, which records the pinned inputs and the flags, then each accepted
  graph with its identity, file, sha256, program, version, licence, LLVM version,
  target, flags, node and edge counts and `digits`, and each rejected dump with its
  reason. `digits` is the decimal scale that campion reported reading the graph at:
  campion stores each cost times 10 to that power as an i64.

The manifest holds no times, absolute paths or host details, and lists graphs in
identity order, so two runs from the same inputs write the same bytes. The script
prints the manifest's sha256 and a summary of the corpus.
"""

import argparse
import hashlib
import json
import shutil
import statistics
import subprocess
import sys
import tarfile
import tomllib
import zipfile
from collections import Counter
from collections.abc import Callable, Iterable, Sequence
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from pathlib import Path
from typing import Any, TypeVar

WORK = Path(__file__).resolve().parent.parent / "target" / "pbqp-corpus"
DOWNLOADS = WORK / "downloads"
LLVM_SOURCE = WORK / "llvm-src"
LLVM_BUILD = WORK / "llvm-build"
RUN = WORK / "run"
CORPUS = RUN / "corpus"

# The parts of the LLVM monorepo that a build of clang and llc reads.
LLVM_PARTS = ("llvm", "clang", "cmake", "third-party", "libc")
MODULE = "module.ll"
DUMP_SUFFIX = ".pbqpgraph"

T = TypeVar("T")
R = TypeVar("R")


@dataclass(frozen=True)
class Archive:
    url: str
    sha256: str

    @property
    def file(self) -> Path:
        return DOWNLOADS / self.url.rsplit("/", 1)[1]


@dataclass(frozen=True)
class Package:
    """A named, versioned and licensed piece of software and the archive it comes in."""

    name: str
    version: str
    licence: str
    archive: Archive


@dataclass(frozen=True)
class Llvm:
    package: Package
    cmake_options: list[str]
    clang_flags: list[str]
    llc_flags: list[str]


@dataclass(frozen=True)
class Target:
    triple: str
    musl_arch: str


@dataclass(frozen=True)
class Program:
    package: Package
    # The program's directory inside the archive, and the base of its sources and include directories.
    directory: str
    # Paths inside the archive.
    licence_files: list[str]
    sources: list[str]
    include: list[str]
    flags: list[str]


@dataclass(frozen=True)
class Spec:
    llvm: Llvm
    headers: Package
    targets: list[Target]
    programs: list[Program]


@dataclass(frozen=True)
class Tools:
    clang: Path
    llc: Path


@dataclass(frozen=True)
class Compilation:
    target: Target
    program: Program
    root: Path
    headers: Path
    source: str

    @property
    def directory(self) -> Path:
        return RUN / "build" / self.target.triple / self.program.package.name / self.source

    def identity(self, function_round: str) -> str:
        return f"{self.target.triple}/{self.program.package.name}/{self.source}/{function_round}"

    def clang_flags(self, llvm: Llvm) -> list[str]:
        """The flags that differ by target and program, after the spec's common flags."""
        return [f"--target={self.target.triple}", *llvm.clang_flags, *self.program.flags]


@dataclass(frozen=True)
class Dump:
    identity: str
    file: Path
    sha256: str
    compilation: Compilation


@dataclass(frozen=True)
class Accepted:
    digits: int
    nodes: int
    edges: int


@dataclass(frozen=True)
class Rejected:
    reason: str


def main() -> int:
    parser = argparse.ArgumentParser(description="Dump PBQP graphs from LLVM over pinned programs.")
    parser.add_argument("campion", type=Path, help="the campion binary, which checks every dump")
    parser.add_argument("spec", type=Path, help="the pinned inputs, such as benchmarks/pbqp-llvm-corpus.toml")
    args = parser.parse_args()
    spec = load_spec(args.spec)
    campion = args.campion.resolve()

    packages = [spec.llvm.package, spec.headers, *(program.package for program in spec.programs)]
    for archive in {package.archive for package in packages}:
        download(archive)
    tools = build_llvm(spec.llvm)

    shutil.rmtree(RUN, ignore_errors=True)
    headers = {target.musl_arch: install_headers(spec.headers, target.musl_arch) for target in spec.targets}
    # Several programs can share an archive, such as the LLVM test-suite, so each archive is unpacked once.
    unpacked = {
        archive: extract(archive.file, RUN / "sources" / archive.file.name)
        for archive in sorted({program.package.archive for program in spec.programs}, key=lambda a: a.url)
    }
    roots = {program.package.name: unpacked[program.package.archive] / program.directory for program in spec.programs}
    compilations = [
        Compilation(target, program, roots[program.package.name], headers[target.musl_arch], source)
        for target in spec.targets
        for program in spec.programs
        for source in expand_sources(roots[program.package.name], program.sources)
    ]
    log(f"compiling {len(compilations)} translation units")
    dumps = sorted(
        (dump for dumps in parallel(lambda c: compile_and_dump(tools, spec.llvm, c), compilations) for dump in dumps),
        key=lambda dump: dump.identity,
    )
    log(f"checking {len(dumps)} dumps with campion")
    verdicts = deduplicate(dumps, parallel(lambda dump: check(campion, dump), dumps))

    manifest = write_corpus(spec, unpacked, dumps, verdicts)
    digest = hashlib.sha256((CORPUS / "manifest.json").read_bytes()).hexdigest()
    print(summary(spec, manifest))
    print(f"manifest sha256 {digest}")
    if not manifest["graphs"]:
        print("no usable graph was dumped", file=sys.stderr)
        return 1
    return 0


def load_spec(path: Path) -> Spec:
    raw = tomllib.loads(path.read_text())

    def package(entry: dict[str, Any]) -> Package:
        return Package(entry["name"], entry["version"], entry["licence"], Archive(entry["url"], entry["sha256"]))

    llvm = raw["llvm"]
    return Spec(
        llvm=Llvm(
            package=package({"name": "llvm", **llvm}),
            cmake_options=llvm["cmake_options"],
            clang_flags=llvm["clang_flags"],
            llc_flags=llvm["llc_flags"],
        ),
        headers=package(raw["headers"]),
        targets=[Target(entry["triple"], entry["musl_arch"]) for entry in raw["target"]],
        programs=[
            Program(
                package(entry),
                entry.get("directory", ""),
                entry["licence_files"],
                entry["sources"],
                entry["include"],
                entry["flags"],
            )
            for entry in raw["program"]
        ],
    )


def download(archive: Archive) -> None:
    """Fetches the archive into the download cache unless it is there, then checks its sha256."""
    if not archive.file.exists():
        log(f"downloading {archive.url}")
        DOWNLOADS.mkdir(parents=True, exist_ok=True)
        partial = archive.file.with_name(archive.file.name + ".partial")
        run(["curl", "-fsSL", "--retry", "3", "-o", str(partial), archive.url])
        partial.rename(archive.file)
    actual = sha256_of(archive.file)
    if actual != archive.sha256:
        raise SystemExit(f"{archive.file} has sha256 {actual}, but the spec pins {archive.sha256}")


def build_llvm(llvm: Llvm) -> Tools:
    """Builds clang and llc, reusing the source tree and build directory while their inputs are unchanged."""
    source_stamp = LLVM_SOURCE / ".campion-sha256"
    archive = llvm.package.archive
    if not source_stamp.exists() or source_stamp.read_text() != archive.sha256:
        shutil.rmtree(LLVM_SOURCE, ignore_errors=True)
        shutil.rmtree(LLVM_BUILD, ignore_errors=True)
        LLVM_SOURCE.mkdir(parents=True)
        log(f"extracting LLVM {llvm.package.version}")
        top = f"llvm-project-{llvm.package.version}.src"
        run(
            [
                "tar",
                "-xJf",
                str(archive.file),
                "-C",
                str(LLVM_SOURCE),
                "--strip-components=1",
                *(f"{top}/{part}" for part in LLVM_PARTS),
            ]
        )
        source_stamp.write_text(archive.sha256)

    options_stamp = LLVM_BUILD / ".campion-cmake-options"
    options = "\n".join(llvm.cmake_options)
    if not options_stamp.exists() or options_stamp.read_text() != options:
        shutil.rmtree(LLVM_BUILD, ignore_errors=True)
        run(
            ["cmake", "-G", "Ninja", "-S", str(LLVM_SOURCE / "llvm"), "-B", str(LLVM_BUILD), *llvm.cmake_options],
            capture=False,
        )
        options_stamp.write_text(options)
    log("building clang and llc")
    run(["ninja", "-C", str(LLVM_BUILD), "clang", "llc"], capture=False)
    return Tools(clang=LLVM_BUILD / "bin" / "clang", llc=LLVM_BUILD / "bin" / "llc")


def install_headers(musl: Package, arch: str) -> Path:
    """Installs musl's headers for one architecture and returns their include directory."""
    directory = RUN / "headers" / arch
    source = extract(musl.archive.file, directory / "source")
    destination = directory / "installed"
    run(["make", "-s", "-C", str(source), "install-headers", f"ARCH={arch}", "prefix=", f"DESTDIR={destination}"])
    return destination / "include"


def extract(archive: Path, destination: Path) -> Path:
    """Unpacks an archive with a single top-level directory into `destination`, which it returns."""
    unpacked = destination.with_name(destination.name + ".unpacked")
    unpacked.mkdir(parents=True)
    if archive.suffix == ".zip":
        with zipfile.ZipFile(archive) as zipped:
            zipped.extractall(unpacked)
    else:
        with tarfile.open(archive) as tarred:
            tarred.extractall(unpacked, filter="data")
    (top,) = unpacked.iterdir()
    top.rename(destination)
    unpacked.rmdir()
    return destination


def expand_sources(root: Path, patterns: Sequence[str]) -> list[str]:
    sources = sorted({path.relative_to(root).as_posix() for pattern in patterns for path in root.glob(pattern)})
    if not sources:
        raise SystemExit(f"no source in {root} matches {list(patterns)}")
    return sources


def compile_and_dump(tools: Tools, llvm: Llvm, compilation: Compilation) -> list[Dump]:
    directory = compilation.directory
    directory.mkdir(parents=True)
    includes = [f"-I{include}" for include in compilation.program.include]
    run(
        [
            str(tools.clang),
            *compilation.clang_flags(llvm),
            "-isystem",
            str(compilation.headers),
            *includes,
            compilation.source,
            "-o",
            str(directory / MODULE),
        ],
        cwd=compilation.root,
    )
    run([str(tools.llc), *llvm.llc_flags, MODULE, "-o", "module.s"], cwd=directory)

    prefix = MODULE + "."
    return [
        Dump(
            compilation.identity(file.name.removeprefix(prefix).removesuffix(DUMP_SUFFIX)),
            file,
            sha256_of(file),
            compilation,
        )
        for file in directory.glob(f"{prefix}*{DUMP_SUFFIX}")
    ]


def check(campion: Path, dump: Dump) -> Accepted | Rejected:
    """Solves the dump with campion's LLVM-style heuristic and counts its nodes and edges.

    The accepted dump records the decimal scale that campion reported reading it at."""
    # A relative path keeps campion's messages, and so the manifest, free of absolute paths.
    path = dump.file.relative_to(RUN).as_posix()
    solved = subprocess.run(
        [str(campion), "pbqp", "solve", "--algorithm", "rn-llvm", "--json", path],
        check=False,
        cwd=RUN,
        capture_output=True,
        text=True,
    )
    match solved.returncode:
        case 0:
            nodes, edges = count_nodes_and_edges(dump.file)
            return Accepted(json.loads(solved.stdout)["costs"]["digits"], nodes, edges)
        case 3:
            return Rejected("infeasible")
        case 4:
            return Rejected("no solution")
        case _:
            message = solved.stderr.strip().splitlines()
            return Rejected(f"campion failed: {message[0] if message else f'exit {solved.returncode}'}")


def count_nodes_and_edges(file: Path) -> tuple[int, int]:
    """Counts the node and edge records of a dump: node lines end with their costs, edge headers with `cols:`."""
    nodes = edges = 0
    for line in file.read_text().splitlines():
        if line.endswith(" cols:"):
            edges += 1
        elif line.endswith("]") and not line.startswith("["):
            nodes += 1
    return nodes, edges


def deduplicate(dumps: Sequence[Dump], verdicts: Sequence[Accepted | Rejected]) -> list[Accepted | Rejected]:
    """Rejects each accepted dump whose content an accepted dump earlier in the list already has."""
    first_with: dict[str, str] = {}
    result: list[Accepted | Rejected] = []
    for dump, verdict in zip(dumps, verdicts, strict=True):
        if isinstance(verdict, Accepted):
            earlier = first_with.setdefault(dump.sha256, dump.identity)
            if earlier != dump.identity:
                verdict = Rejected(f"duplicate of {earlier}")
        result.append(verdict)
    return result


def write_corpus(
    spec: Spec, unpacked: dict[Archive, Path], dumps: Sequence[Dump], verdicts: Sequence[Accepted | Rejected]
) -> dict[str, Any]:
    """Copies the accepted graphs and the licences into the corpus and writes its manifest, which it returns."""
    llvm = spec.llvm
    licences: dict[str, list[str]] = {}
    for program in spec.programs:
        name = program.package.name
        licences[name] = []
        for licence_file in program.licence_files:
            relative = Path("licences") / name / Path(licence_file).name
            (CORPUS / relative).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(unpacked[program.package.archive] / licence_file, CORPUS / relative)
            licences[name].append(relative.as_posix())

    graphs = []
    rejected = []
    for dump, verdict in zip(dumps, verdicts, strict=True):
        if isinstance(verdict, Rejected):
            rejected.append({"id": dump.identity, "sha256": dump.sha256, "reason": verdict.reason})
            continue
        relative = Path("graphs") / f"{dump.identity}{DUMP_SUFFIX}"
        (CORPUS / relative).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(dump.file, CORPUS / relative)
        program = dump.compilation.program
        graphs.append(
            {
                "id": dump.identity,
                "file": relative.as_posix(),
                "sha256": dump.sha256,
                "program": program.package.name,
                "version": program.package.version,
                "licence": program.package.licence,
                "llvm": llvm.package.version,
                "target": dump.compilation.target.triple,
                "clang_flags": dump.compilation.clang_flags(llvm),
                "llc_flags": llvm.llc_flags,
                "digits": verdict.digits,
                "nodes": verdict.nodes,
                "edges": verdict.edges,
            }
        )

    def provenance(package: Package) -> dict[str, str]:
        return {
            "name": package.name,
            "version": package.version,
            "url": package.archive.url,
            "sha256": package.archive.sha256,
            "licence": package.licence,
        }

    manifest = {
        "schema_version": 1,
        "llvm": {**provenance(llvm.package), "cmake_options": llvm.cmake_options},
        "headers": provenance(spec.headers),
        "targets": [target.triple for target in spec.targets],
        "clang_flags": llvm.clang_flags,
        "llc_flags": llvm.llc_flags,
        "programs": [
            {
                **provenance(program.package),
                "directory": program.directory,
                "licence_files": licences[program.package.name],
                "include": program.include,
                "flags": program.flags,
            }
            for program in spec.programs
        ],
        "graphs": graphs,
        "rejected": rejected,
    }
    (CORPUS / "manifest.json").write_text(json.dumps(manifest, indent=1) + "\n")
    return manifest


def summary(spec: Spec, manifest: dict[str, Any]) -> str:
    graphs = manifest["graphs"]
    reasons = Counter(
        "duplicate" if entry["reason"].startswith("duplicate of") else entry["reason"].split(":")[0]
        for entry in manifest["rejected"]
    )
    per_program = Counter(graph["program"] for graph in graphs)
    lines = [
        f"programs {len(spec.programs)}, targets {len(spec.targets)}",
        f"accepted {len(graphs)}, rejected {len(manifest['rejected'])} {dict(sorted(reasons.items()))}",
        f"accepted per program {dict(sorted(per_program.items()))}",
    ]
    for key in ("nodes", "edges"):
        lines.append(f"{key} {distribution([graph[key] for graph in graphs])}")
    return "\n".join(lines)


def distribution(values: Sequence[int]) -> str:
    if not values:
        return "none"
    ordered = sorted(values)

    def percentile(p: int) -> int:
        """The nearest-rank percentile."""
        return ordered[max(0, -(-p * len(ordered) // 100) - 1)]

    return (
        f"min {ordered[0]}, median {statistics.median_low(ordered)}, p90 {percentile(90)}, "
        f"p99 {percentile(99)}, max {ordered[-1]}"
    )


def parallel(function: Callable[[T], R], items: Iterable[T]) -> list[R]:
    """Maps over the items on a thread per core, keeping their order."""
    with ThreadPoolExecutor() as executor:
        return list(executor.map(function, items))


def run(command: Sequence[str], cwd: Path | None = None, capture: bool = True) -> None:
    """Runs a command that must succeed. A long build passes `capture=False` to show its progress on stderr."""
    result = subprocess.run(
        command,
        check=False,
        cwd=cwd,
        stdout=subprocess.PIPE if capture else sys.stderr,
        stderr=subprocess.STDOUT if capture else None,
        text=True,
    )
    if result.returncode != 0:
        raise SystemExit(f"{' '.join(command)} failed in {cwd or Path.cwd()}:\n{result.stdout or ''}")


def sha256_of(file: Path) -> str:
    digest = hashlib.sha256()
    with file.open("rb") as stream:
        for block in iter(lambda: stream.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def log(message: str) -> None:
    print(message, file=sys.stderr, flush=True)


if __name__ == "__main__":
    sys.exit(main())
