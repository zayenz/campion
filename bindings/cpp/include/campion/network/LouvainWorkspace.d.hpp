#ifndef CAMPION_network_LouvainWorkspace_D_HPP
#define CAMPION_network_LouvainWorkspace_D_HPP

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
namespace capi { struct LouvainWorkspace; }
class LouvainWorkspace;
struct LouvainOptions;
class NetworkError;
} // namespace network
} // namespace campion



namespace campion::network {
namespace capi {
    struct LouvainWorkspace;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * The buffers of Louvain, reused between solves.
 */
class LouvainWorkspace {
public:

  inline static std::unique_ptr<campion::network::LouvainWorkspace> create();

  /**
   * Finds communities of `graph` by seeded Louvain, comparing gains exactly.
   * Without `weights` it takes the simple graph underneath; with them, one
   * non-negative weight per edge, every edge counts with its weight.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::network::Communities>, campion::network::NetworkError> solve(const campion::graph::Graph& graph, std::optional<campion::diplomat::span<const int64_t>> weights, campion::network::LouvainOptions options);

    inline const campion::network::capi::LouvainWorkspace* AsFFI() const;
    inline campion::network::capi::LouvainWorkspace* AsFFI();
    inline static const campion::network::LouvainWorkspace* FromFFI(const campion::network::capi::LouvainWorkspace* ptr);
    inline static campion::network::LouvainWorkspace* FromFFI(campion::network::capi::LouvainWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    LouvainWorkspace() = delete;
    LouvainWorkspace(const campion::network::LouvainWorkspace&) = delete;
    LouvainWorkspace(campion::network::LouvainWorkspace&&) noexcept = delete;
    LouvainWorkspace operator=(const campion::network::LouvainWorkspace&) = delete;
    LouvainWorkspace operator=(campion::network::LouvainWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_network_LouvainWorkspace_D_HPP
