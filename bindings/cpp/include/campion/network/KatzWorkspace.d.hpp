#ifndef CAMPION_network_KatzWorkspace_D_HPP
#define CAMPION_network_KatzWorkspace_D_HPP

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
namespace capi { struct Katz; }
class Katz;
namespace capi { struct KatzWorkspace; }
class KatzWorkspace;
struct KatzOptions;
class NetworkError;
} // namespace network
} // namespace campion



namespace campion::network {
namespace capi {
    struct KatzWorkspace;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * The buffers of Katz centrality's fixed-point iteration, reused between solves.
 */
class KatzWorkspace {
public:

  inline static std::unique_ptr<campion::network::KatzWorkspace> create();

  /**
   * Finds the Katz centrality of `graph`, where A counts links as PageRank does.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::network::Katz>, campion::network::NetworkError> solve(const campion::graph::Graph& graph, campion::network::KatzOptions options);

  /**
   * Finds the Katz centrality of `graph`, along each edge from its source to its
   * target.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::network::Katz>, campion::network::NetworkError> solve(const campion::graph::Digraph& graph, campion::network::KatzOptions options);

    inline const campion::network::capi::KatzWorkspace* AsFFI() const;
    inline campion::network::capi::KatzWorkspace* AsFFI();
    inline static const campion::network::KatzWorkspace* FromFFI(const campion::network::capi::KatzWorkspace* ptr);
    inline static campion::network::KatzWorkspace* FromFFI(campion::network::capi::KatzWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    KatzWorkspace() = delete;
    KatzWorkspace(const campion::network::KatzWorkspace&) = delete;
    KatzWorkspace(campion::network::KatzWorkspace&&) noexcept = delete;
    KatzWorkspace operator=(const campion::network::KatzWorkspace&) = delete;
    KatzWorkspace operator=(campion::network::KatzWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_network_KatzWorkspace_D_HPP
