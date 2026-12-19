#ifndef CAMPION_network_DiameterWorkspace_D_HPP
#define CAMPION_network_DiameterWorkspace_D_HPP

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
namespace capi { struct Diameter; }
class Diameter;
namespace capi { struct DiameterWorkspace; }
class DiameterWorkspace;
class NetworkError;
} // namespace network
} // namespace campion



namespace campion::network {
namespace capi {
    struct DiameterWorkspace;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * The buffers of the diameter solve, reused between solves.
 */
class DiameterWorkspace {
public:

  inline static std::unique_ptr<campion::network::DiameterWorkspace> create();

  /**
   * Finds the diameter of `graph` by iFUB. Without `weights` a distance counts the
   * edges of a shortest path; with them, one positive finite weight per edge, it
   * sums the weights.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::network::Diameter>, campion::network::NetworkError> solve(const campion::graph::Graph& graph, std::optional<campion::diplomat::span<const int64_t>> weights);

  /**
   * Finds the diameter of `graph` by a search from every node, along each edge
   * from its source to its target.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::network::Diameter>, campion::network::NetworkError> solve(const campion::graph::Digraph& graph, std::optional<campion::diplomat::span<const int64_t>> weights);

    inline const campion::network::capi::DiameterWorkspace* AsFFI() const;
    inline campion::network::capi::DiameterWorkspace* AsFFI();
    inline static const campion::network::DiameterWorkspace* FromFFI(const campion::network::capi::DiameterWorkspace* ptr);
    inline static campion::network::DiameterWorkspace* FromFFI(campion::network::capi::DiameterWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    DiameterWorkspace() = delete;
    DiameterWorkspace(const campion::network::DiameterWorkspace&) = delete;
    DiameterWorkspace(campion::network::DiameterWorkspace&&) noexcept = delete;
    DiameterWorkspace operator=(const campion::network::DiameterWorkspace&) = delete;
    DiameterWorkspace operator=(campion::network::DiameterWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_network_DiameterWorkspace_D_HPP
