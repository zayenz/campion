#ifndef CAMPION_network_LeidenWorkspace_D_HPP
#define CAMPION_network_LeidenWorkspace_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
namespace campion {
namespace graph {
namespace capi { struct Graph; }
class Graph;
} // namespace graph
} // namespace campion
namespace campion {
namespace network {
namespace capi { struct Communities; }
class Communities;
namespace capi { struct LeidenWorkspace; }
class LeidenWorkspace;
struct LeidenOptions;
class NetworkError;
} // namespace network
} // namespace campion



namespace campion::network {
namespace capi {
    struct LeidenWorkspace;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * The buffers of Leiden, reused between solves.
 */
class LeidenWorkspace {
public:

  inline static std::unique_ptr<campion::network::LeidenWorkspace> create();

  /**
   * Finds connected communities of `graph` by seeded Leiden, with exact gains,
   * reading the graph and the weights as `LouvainWorkspace::solve` does. A seed
   * repeats its result on one platform, but not necessarily across platforms.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::network::Communities>, campion::network::NetworkError> solve(const campion::graph::Graph& graph, std::optional<campion::diplomat::span<const int64_t>> weights, campion::network::LeidenOptions options);

    inline const campion::network::capi::LeidenWorkspace* AsFFI() const;
    inline campion::network::capi::LeidenWorkspace* AsFFI();
    inline static const campion::network::LeidenWorkspace* FromFFI(const campion::network::capi::LeidenWorkspace* ptr);
    inline static campion::network::LeidenWorkspace* FromFFI(campion::network::capi::LeidenWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    LeidenWorkspace() = delete;
    LeidenWorkspace(const campion::network::LeidenWorkspace&) = delete;
    LeidenWorkspace(campion::network::LeidenWorkspace&&) noexcept = delete;
    LeidenWorkspace operator=(const campion::network::LeidenWorkspace&) = delete;
    LeidenWorkspace operator=(campion::network::LeidenWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_network_LeidenWorkspace_D_HPP
