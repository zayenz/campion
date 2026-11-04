# Campion development commands. Run `just` to list them.

# Keep in step with the diplomat dependency of crates/campion-ffi.
diplomat_version := "0.17.0"
diplomat_tool := justfile_directory() / "target/tools/bin/diplomat-tool"
msrv := "1.88.0"
cmake_build := "target/cmake"

# Hand-written C++ sources; Diplomat owns cpp/include/campion.
cpp_sources := "find cpp -type f -name '*.?pp' -not -path 'cpp/include/campion/*'"

[private]
default:
    @just --list

# Check formatting, lints, generated headers and tests in every language.
check: rust python cpp

# Format Rust, Python and C++ sources in place.
fmt: python-env
    cargo fmt --all
    uv run --locked --no-sync ruff format python
    {{ cpp_sources }} | xargs uv run --locked --no-sync clang-format -i

# Check the Rust workspace: format, Clippy, tests and docs.
rust:
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked

# Test the Rust workspace with the minimum supported Rust version.
msrv:
    cargo +{{ msrv }} test --workspace --locked

# Build the Python extension in place and check the Python package.
python: python-env
    uv run --locked --no-sync maturin develop --locked
    uv run --locked --no-sync ruff format --check python
    uv run --locked --no-sync ruff check python
    uv run --locked --no-sync ty check python
    uv run --locked --no-sync pytest -q

# Build and test the C++ interface, then check formatting and clang-tidy.
cpp: ffi-check python-env
    cmake -S cpp -B {{ cmake_build }} -DCMAKE_EXPORT_COMPILE_COMMANDS=ON
    cmake --build {{ cmake_build }}
    ctest --test-dir {{ cmake_build }} --output-on-failure
    {{ cpp_sources }} | xargs uv run --locked --no-sync clang-format --dry-run --Werror
    {{ cpp_sources }} -name '*.cpp' | xargs uv run --locked --no-sync clang-tidy --quiet -p {{ cmake_build }}

# Regenerate the C++ headers from the campion-ffi bridge.
ffi-generate: diplomat-tool
    rm -rf cpp/include/campion
    cd crates/campion-ffi && {{ diplomat_tool }} cpp ../../cpp/include/campion --entry src/lib.rs --config-file config.toml --silent

# Check that the committed C++ headers match the campion-ffi bridge.
ffi-check: diplomat-tool
    rm -rf target/ffi-check
    cd crates/campion-ffi && {{ diplomat_tool }} cpp ../../target/ffi-check --entry src/lib.rs --config-file config.toml --silent
    diff -r target/ffi-check cpp/include/campion

[private]
diplomat-tool:
    cargo install diplomat-tool --version {{ diplomat_version }} --locked --root target/tools --quiet

[private]
python-env:
    uv sync --locked --no-install-project
