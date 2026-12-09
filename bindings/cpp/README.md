# Campion C++ bindings

`campion-ffi` uses [Diplomat](https://github.com/rust-diplomat/diplomat) to
generate a C ABI and a header-only C++23 API over it in
`bindings/cpp/include/campion`, organised by family (`campion/graph/`,
`campion/pbqp/`, and so on). One library is shipped so opaque handles cross
family boundaries and multiple Rust static libraries do not collide
([ADR 0004](../../docs/adr/0004-cpp-through-diplomat.md)).

The C++ API uses RAII handles, `std::span`, `std::optional`, and Diplomat result
types instead of throwing exceptions. Panics in Rust are caught at the boundary
and reported as a `Panic` error variant.

## Consuming `Campion::campion`

### Prebuilt archive (no Rust toolchain required)

Build an archive for the current host with `just cpp-archive` (written to
`target/archive/`), unpack it, add its root to `CMAKE_PREFIX_PATH`, and link:

```cmake
find_package(Campion REQUIRED)
target_link_libraries(my_app PRIVATE Campion::campion)
```

### From source (requires Rust)

Add `bindings/cpp` directly via CMake; Corrosion builds `campion-ffi`:

```cmake
add_subdirectory(path/to/campion/bindings/cpp)
target_link_libraries(my_app PRIVATE Campion::campion)
```

## Example

```cpp
#include <array>
#include <campion/graph/Digraph.hpp>
#include <campion/graph/Int64FlowWorkspace.hpp>

namespace graph = campion::graph;

const std::array<uint32_t, 5> sources{0, 0, 1, 1, 2};
const std::array<uint32_t, 5> targets{1, 2, 2, 3, 3};
const std::array<int64_t, 5> capacities{3, 2, 1, 2, 3};

auto network = graph::Digraph::create(4, sources, targets).ok().value();
auto workspace = graph::Int64FlowWorkspace::create();
auto status = workspace->maximum_flow(*network, capacities, 0, 3).ok().value();
```

See the [algorithm index](../../docs/algorithms/README.md) for per-algorithm
C++ examples, workspace lifetimes, and error codes.

## Build, regenerate, and test

From the repository root:

```sh
just ffi-generate  # regenerate committed headers after editing bindings/cpp/src
just cpp           # header check, CMake build, CTest, clang-format, clang-tidy, archive test
just cpp-archive   # build a standalone archive in target/archive
```

Treat `bindings/cpp/include/campion` as generated output: edit `bindings/cpp/src`,
run `just ffi-generate`, and commit both together. The `diplomat_version` in
`justfile` must match `bindings/cpp/Cargo.toml`.
