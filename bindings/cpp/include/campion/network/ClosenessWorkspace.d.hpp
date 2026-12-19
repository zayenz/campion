#ifndef CAMPION_network_ClosenessWorkspace_D_HPP
#define CAMPION_network_ClosenessWorkspace_D_HPP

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
namespace capi { struct Digraph; }
class Digraph;
namespace capi { struct Graph; }
class Graph;
} // namespace graph
} // namespace campion
namespace campion {
namespace network {
namespace capi { struct Closeness; }
class Closeness;
namespace capi { struct ClosenessWorkspace; }
class ClosenessWorkspace;
class NetworkError;
} // namespace network
} // namespace campion



namespace campion::network {
namespace capi {
    struct ClosenessWorkspace;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * The buffers of the closeness solve, reused between solves.
 */
class ClosenessWorkspace {
public:

  inline static std::unique_ptr<campion::network::ClosenessWorkspace> create();

  /**
   * Finds every node's closeness, with the Wasserman-Faust correction, and
   * harmonic closeness in `graph` by a search from every node, with distances as
   * `DiameterWorkspace::solve` takes them.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::network::Closeness>, campion::network::NetworkError> solve(const campion::graph::Graph& graph, std::optional<campion::diplomat::span<const int64_t>> weights);

  /**
   * Finds every node's closeness in `graph` from the distances to it.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::network::Closeness>, campion::network::NetworkError> solve(const campion::graph::Digraph& graph, std::optional<campion::diplomat::span<const int64_t>> weights);

    inline const campion::network::capi::ClosenessWorkspace* AsFFI() const;
    inline campion::network::capi::ClosenessWorkspace* AsFFI();
    inline static const campion::network::ClosenessWorkspace* FromFFI(const campion::network::capi::ClosenessWorkspace* ptr);
    inline static campion::network::ClosenessWorkspace* FromFFI(campion::network::capi::ClosenessWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    ClosenessWorkspace() = delete;
    ClosenessWorkspace(const campion::network::ClosenessWorkspace&) = delete;
    ClosenessWorkspace(campion::network::ClosenessWorkspace&&) noexcept = delete;
    ClosenessWorkspace operator=(const campion::network::ClosenessWorkspace&) = delete;
    ClosenessWorkspace operator=(campion::network::ClosenessWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_network_ClosenessWorkspace_D_HPP
