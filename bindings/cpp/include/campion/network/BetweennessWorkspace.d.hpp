#ifndef CAMPION_network_BetweennessWorkspace_D_HPP
#define CAMPION_network_BetweennessWorkspace_D_HPP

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
namespace capi { struct Betweenness; }
class Betweenness;
namespace capi { struct BetweennessWorkspace; }
class BetweennessWorkspace;
struct BetweennessOptions;
class NetworkError;
} // namespace network
} // namespace campion



namespace campion::network {
namespace capi {
    struct BetweennessWorkspace;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * The buffers of Brandes' algorithm, reused between solves.
 */
class BetweennessWorkspace {
public:

  inline static std::unique_ptr<campion::network::BetweennessWorkspace> create();

  /**
   * Finds every node's and every edge's betweenness in `graph` by Brandes'
   * algorithm, with shortest paths as `DiameterWorkspace::solve` takes them. Each
   * unordered pair of nodes counts once.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::network::Betweenness>, campion::network::NetworkError> solve(const campion::graph::Graph& graph, std::optional<campion::diplomat::span<const int64_t>> weights, campion::network::BetweennessOptions options);

  /**
   * Finds every node's and every edge's betweenness in `graph`, along each edge
   * from its source to its target.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::network::Betweenness>, campion::network::NetworkError> solve(const campion::graph::Digraph& graph, std::optional<campion::diplomat::span<const int64_t>> weights, campion::network::BetweennessOptions options);

    inline const campion::network::capi::BetweennessWorkspace* AsFFI() const;
    inline campion::network::capi::BetweennessWorkspace* AsFFI();
    inline static const campion::network::BetweennessWorkspace* FromFFI(const campion::network::capi::BetweennessWorkspace* ptr);
    inline static campion::network::BetweennessWorkspace* FromFFI(campion::network::capi::BetweennessWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    BetweennessWorkspace() = delete;
    BetweennessWorkspace(const campion::network::BetweennessWorkspace&) = delete;
    BetweennessWorkspace(campion::network::BetweennessWorkspace&&) noexcept = delete;
    BetweennessWorkspace operator=(const campion::network::BetweennessWorkspace&) = delete;
    BetweennessWorkspace operator=(campion::network::BetweennessWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_network_BetweennessWorkspace_D_HPP
