# Campion development commands. Run `just` to list them.

# Keep in step with the diplomat dependency of bindings/cpp.
diplomat_version := "0.17.0"
diplomat_tool := justfile_directory() / "target/tools/bin/diplomat-tool"
# Keep in step with the VeriPB version the proof tests are written for.
veripb_version := "3.0.2"
veripb := justfile_directory() / "target/tools/bin/veripb"
msrv := "1.88.0"
cmake_build := "target/cmake"
version := `sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml`
archive_name := "campion-" + version + "-" + `rustc --print host-tuple`

# Hand-written C++ sources; Diplomat owns bindings/cpp/include/campion.
cpp_sources := "find bindings/cpp -type f -name '*.?pp' -not -path 'bindings/cpp/include/campion/*'"

[private]
default:
    @just --list

# Check formatting, lints, generated headers and tests in every language.
check: rust python cpp

# Format Rust, Python and C++ sources in place.
fmt: python-env
    cargo fmt --all
    uv run --locked --no-sync ruff format bindings/python
    {{ cpp_sources }} | xargs uv run --locked --no-sync clang-format -i

# Check the Rust workspace: format, Clippy, tests and docs, with the command and bench also built with experimental clustering.
rust:
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked
    cargo clippy -p campion-cli -p campion-bench --all-targets --locked --features campion-cli/clustering-experimental,campion-bench/clustering-experimental -- -D warnings
    # Only clustering changes with this feature. The workspace run covers the other families.
    cargo test -p campion-cli --locked --features clustering-experimental --test clustering
    cargo test -p campion-bench --locked --features clustering-experimental --bin campion-bench -- clustering e_means
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked

# Test the Rust workspace with the minimum supported Rust version.
msrv:
    cargo +{{ msrv }} test --workspace --locked

# Run a benchmark manifest, with any campion-bench options such as `--solver ID` or `--cost-type i128`, and print its JSON lines.
[positional-arguments]
bench manifest="benchmarks/pbqp-generated.toml" *options:
    cargo run --release --locked -p campion-bench -- "$@"

# Fetch the DIMACS road networks of benchmarks/road-networks.txt, check their checksums, and time point-to-point routing on them.
road-benchmark:
    #!/usr/bin/env bash
    set -euo pipefail
    dir=target/road-networks
    mkdir -p "$dir"
    grep -v '^#' benchmarks/road-networks.txt | while read -r name sha256 urls; do
        [ -n "$name" ] || continue
        if [ ! -f "$dir/$name" ]; then
            for url in $urls; do
                if curl --fail --silent --show-error --location --retry 4 --retry-delay 15 --output "$dir/$name.part" "$url" \
                    && [ "$(shasum -a 256 "$dir/$name.part" | cut -d' ' -f1)" = "$sha256" ]; then
                    mv "$dir/$name.part" "$dir/$name"
                    echo "fetched $name from $url" >&2
                    break
                fi
                echo "no $name with the pinned checksum at $url" >&2
            done
            rm -f "$dir/$name.part"
        fi
        [ -f "$dir/$name" ] || { echo "no URL gave $name with the pinned checksum" >&2; exit 1; }
        [ "$(shasum -a 256 "$dir/$name" | cut -d' ' -f1)" = "$sha256" ] || { echo "$name: checksum mismatch" >&2; exit 1; }
        case "$name" in *.gz) gunzip --stdout "$dir/$name" > "$dir/${name%.gz}" ;; esac
    done
    cargo bench --locked -p campion-path-search --bench road_networks --no-run
    echo "commit $(git describe --always --dirty --abbrev=8), $(rustc --version), $(sysctl -n machdep.cpu.brand_string 2>/dev/null || uname -m)"
    echo "before: $(uptime)"
    cargo bench --locked -p campion-path-search --bench road_networks -- "$PWD/$dir"
    echo "after: $(uptime)"

# Compare every graph and network command with NetworkX or SciPy, and min-cost flow with NetworkX and OR-tools, on their manifests' instances.
crosscheck:
    cargo build --release --locked -p campion-cli -p campion-bench
    uv run --locked --isolated --only-group crosscheck python benchmarks/crosscheck.py target/release/campion target/release/campion-bench

# Compare Gale-Shapley and stable roommates with the Python matching package on their manifests' instances.
crosscheck-stable-matching:
    cargo build --release --locked -p campion-cli -p campion-bench
    uv run --locked --isolated --only-group stable-matching python benchmarks/stable_matching_crosscheck.py target/release/campion target/release/campion-bench

# Fetch Taillard's flow-shop and job-shop files of benchmarks/taillard-published.txt, check their checksums, and compare every instance with the one generated from its seeds.
crosscheck-taillard:
    #!/usr/bin/env bash
    set -euo pipefail
    dir=target/taillard
    mkdir -p "$dir"
    files=()
    while read -r name sha256 urls; do
        if [ ! -f "$dir/$name" ]; then
            for url in $urls; do
                if curl --fail --silent --show-error --location --connect-timeout 20 --retry 3 --retry-delay 10 --output "$dir/$name.part" "$url" \
                    && [ "$(shasum -a 256 "$dir/$name.part" | cut -d' ' -f1)" = "$sha256" ]; then
                    mv "$dir/$name.part" "$dir/$name"
                    echo "fetched $name from $url" >&2
                    break
                fi
                echo "no $name with the pinned checksum at $url" >&2
            done
            rm -f "$dir/$name.part"
        fi
        [ -f "$dir/$name" ] || { echo "no URL gave $name with the pinned checksum" >&2; exit 1; }
        [ "$(shasum -a 256 "$dir/$name" | cut -d' ' -f1)" = "$sha256" ] || { echo "$name: checksum mismatch" >&2; exit 1; }
        files+=("$dir/$name")
    done < <(grep -v -e '^#' -e '^$' benchmarks/taillard-published.txt)
    cargo run --release --locked -p campion-shop-scheduling --features generators --example taillard_crosscheck -- "${files[@]}"

# Compare an exact PBQP solver, `--solver ID` or each manifest's own, with toulbar2 on the manifests' instances, by default the dfs-bab and public ones.
[positional-arguments]
crosscheck-toulbar2 *arguments:
    cargo build --release --locked -p campion-cli -p campion-bench
    uv run --locked --isolated --only-group toulbar2 python benchmarks/toulbar2_crosscheck.py target/release/campion target/release/campion-bench "$@"

# Compare Campion's e-means with Faiss's NumpyEmeans on SIFT and DEEP subsets by their median nearest-final-centroid SSE over seeds.
crosscheck-emeans *options:
    cargo build --release --locked -p campion-cli --features clustering-experimental
    uv run --locked --isolated --only-group emeans python benchmarks/emeans_crosscheck.py target/release/campion {{ options }}

# Measure e-means's epochs and time to reach Lloyd@25's SSE on SIFT and DEEP subsets, with mini-batch on the same epochs.
emeans-evidence *options:
    cargo build --release --locked -p campion-cli --features clustering-experimental
    uv run --locked --isolated --only-group emeans python benchmarks/emeans_evidence.py target/release/campion {{ options }}

# Measure toulbar2's defaults and bare search on a manifest's fetched instances, one JSON line per run.
toulbar2-reference manifest="benchmarks/pbqp-gap.toml" *options:
    cargo build --release --locked -p campion-cli
    uv run --locked --isolated --only-group toulbar2 python benchmarks/toulbar2_reference.py target/release/campion {{ manifest }} {{ options }}

# Time OR-tools' min-cost flow against SSP and network simplex on the flow manifests' networks, by median paired ratios.
flow-reference *options:
    cargo build --release --locked -p campion-cli -p campion-bench
    uv run --locked --isolated --only-group crosscheck python benchmarks/flow_reference.py target/release/campion target/release/campion-bench {{ options }}

# Compare the resource-constrained path solvers with ESPPRC, cloned at a pinned revision into target/espprc; raw records go to target/espprc/results.
[positional-arguments]
espprc-reference *options:
    #!/usr/bin/env bash
    set -euo pipefail
    revision=163258d14db25129fcfea3ecf1aba3997717218b
    source=target/espprc/source
    [ -d "$source" ] || git clone --quiet https://github.com/rezamirjaliliphd/ESPPRC.git "$source"
    git -C "$source" checkout --quiet "$revision" 2>/dev/null || { git -C "$source" fetch --quiet origin; git -C "$source" checkout --quiet "$revision"; }
    cmake -S benchmarks/espprc -B target/espprc/build -DCMAKE_BUILD_TYPE=Release -DESPPRC_SOURCE_DIR="$PWD/$source" \
        -DCMAKE_DISABLE_FIND_PACKAGE_fmt=ON -DCMAKE_DISABLE_FIND_PACKAGE_spdlog=ON
    cmake --build target/espprc/build
    cargo build --release --locked -p campion-resource-constrained-path --example espprc_reference
    uv run --script benchmarks/espprc_reference.py target/release/examples/espprc_reference target/espprc/build/espprc-driver "$source" "$@"

# Solve a manifest's instances with every proof-logging solver, with and without proofs, and check every proof with VeriPB, by default the PBQP proof manifest.
proof-check manifest="benchmarks/pbqp-proof.toml" timeout="600" *algorithms: veripb-tool
    cargo build --release --locked -p campion-cli -p campion-bench
    uv run --script benchmarks/proof_check.py target/release/campion target/release/campion-bench {{ veripb }} {{ manifest }} {{ timeout }} {{ algorithms }}

# Run exact PBQP configurations over both benchmark tracks (run BENCH OUT SOLVER...), or rank them (summarize OUT SOLVER...).
pbqp-study *args:
    cargo build --release --locked -p campion-bench
    uv run --script benchmarks/pbqp_study.py {{ args }}

# Build a pinned LLVM and dump the PBQP graphs of its register allocator over the pinned programs into target/pbqp-corpus/run/corpus.
pbqp-llvm-corpus spec="benchmarks/pbqp-llvm-corpus.toml":
    cargo build --release --locked -p campion-cli
    uv run --script benchmarks/pbqp_llvm_corpus.py target/release/campion {{ spec }}

# Install the pinned VeriPB and run the tier-2 proof tests of campion-proof, campion-pbqp, campion-clique and campion-machine-scheduling.
veripb: veripb-tool
    VERIPB={{ veripb }} cargo test --locked -p campion-proof -p campion-pbqp -p campion-clique -p campion-machine-scheduling --test veripb -- --ignored
    VERIPB={{ veripb }} cargo test --locked -p campion-pbqp --lib proof::log::tests -- --ignored

# Build the Python extension in place and check the Python package.
python: python-env
    uv run --locked --no-sync maturin develop --locked
    uv run --locked --no-sync ruff format --check bindings/python
    uv run --locked --no-sync ruff check bindings/python
    uv run --locked --no-sync ty check bindings/python
    uv run --locked --no-sync pytest -q

# Build and test the C++ interface, check formatting and clang-tidy, then test the archive.
cpp: ffi-check python-env && cpp-archive-test
    cmake -S bindings/cpp -B {{ cmake_build }} -DCMAKE_EXPORT_COMPILE_COMMANDS=ON
    cmake --build {{ cmake_build }}
    ctest --test-dir {{ cmake_build }} --output-on-failure
    {{ cpp_sources }} | xargs uv run --locked --no-sync clang-format --dry-run --Werror
    {{ cpp_sources }} -name '*.cpp' | xargs uv run --locked --no-sync clang-tidy --quiet -p {{ cmake_build }}

# Build the prebuilt C++ archive for this host in target/archive.
cpp-archive:
    #!/usr/bin/env bash
    set -euo pipefail
    stage=target/archive/{{ archive_name }}
    rm -rf "$stage" "$stage.tar.gz"
    mkdir -p "$stage/lib"
    # No panic-injection and no panic=abort: the bridge's panic guard needs unwinding.
    # CI forces Cargo's colours on, which would hide the note from sed below.
    RUSTFLAGS="--remap-path-prefix=$HOME=~" cargo rustc --release --locked --color never \
        --target-dir target/archive/cargo -p campion-ffi --lib --crate-type staticlib \
        -- --print native-static-libs 2>&1 | tee target/archive/build.log
    native_libs=$(sed -n 's/^note: native-static-libs: //p' target/archive/build.log | sed 's/ -/;-/g')
    test -n "$native_libs"
    cp -R bindings/cpp/include "$stage/include"
    cp target/archive/cargo/release/libcampion_ffi.a "$stage/lib/libcampion.a"
    cmake -DCAMPION_VERSION={{ version }} "-DCAMPION_NATIVE_LIBS=$native_libs" \
        "-DCAMPION_PACKAGE_DIR=$stage/lib/cmake/Campion" -P bindings/cpp/package/write-package.cmake
    COPYFILE_DISABLE=1 tar --no-xattrs --owner=0 --group=0 --numeric-owner \
        -czf "$stage.tar.gz" -C target/archive {{ archive_name }}

# Build and run a small consumer against the unpacked archive with no Rust toolchain.
cpp-archive-test: cpp-archive
    #!/usr/bin/env bash
    set -euo pipefail
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    tar -xzf target/archive/{{ archive_name }}.tar.gz -C "$work"
    mkdir "$work/bin" "$work/home"
    ln -s "$(command -v cmake)" "$work/bin/cmake"
    # Corrosion also looks in ~/.cargo/bin, so HOME has to go along with PATH.
    no_rust=(env -i "HOME=$work/home" "PATH=$work/bin:/usr/bin:/bin")
    if "${no_rust[@]}" sh -c 'command -v cargo || command -v rustc || command -v rustup'; then
        echo 'Rust is still on the path' >&2
        exit 1
    fi
    "${no_rust[@]}" cmake -S bindings/cpp/tests/archive -B "$work/build" \
        -DCAMPION_EXPECTED_VERSION={{ version }} \
        "-DCMAKE_PREFIX_PATH=$work/{{ archive_name }}" \
        -DCMAKE_FIND_USE_PACKAGE_REGISTRY=OFF
    "${no_rust[@]}" cmake --build "$work/build"
    test ! -e "$work/build/_deps"
    consumer_output=$("${no_rust[@]}" "$work/build/consumer")
    test "$consumer_output" = "{{ version }} 175"
    if LC_ALL=C grep -rlF -e "$HOME" -e campion_test_panic_on_next_call "$work/{{ archive_name }}"; then
        echo 'The archive holds a home directory path or the panic-injection hook' >&2
        exit 1
    fi
    echo "$consumer_output"

# Regenerate the C++ headers from the campion-ffi bridge.
ffi-generate: diplomat-tool
    rm -rf bindings/cpp/include/campion
    cd bindings/cpp && {{ diplomat_tool }} cpp include/campion --entry src/lib.rs --config-file config.toml --silent

# Check that the committed C++ headers match the campion-ffi bridge.
ffi-check: diplomat-tool
    rm -rf target/ffi-check
    cd bindings/cpp && {{ diplomat_tool }} cpp ../../target/ffi-check --entry src/lib.rs --config-file config.toml --silent
    diff -r target/ffi-check bindings/cpp/include/campion

[private]
diplomat-tool:
    cargo install diplomat-tool --version {{ diplomat_version }} --locked --root target/tools --quiet

[private]
veripb-tool:
    cargo install veripb --version {{ veripb_version }} --locked --root target/tools --quiet

[private]
python-env:
    uv sync --locked --no-install-project
