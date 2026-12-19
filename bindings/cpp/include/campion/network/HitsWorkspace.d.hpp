#ifndef CAMPION_network_HitsWorkspace_D_HPP
#define CAMPION_network_HitsWorkspace_D_HPP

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
namespace capi { struct Hits; }
class Hits;
namespace capi { struct HitsWorkspace; }
class HitsWorkspace;
struct HitsOptions;
class NetworkError;
} // namespace network
} // namespace campion



namespace campion::network {
namespace capi {
    struct HitsWorkspace;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * The buffers of HITS's power iteration, reused between solves.
 */
class HitsWorkspace {
public:

  inline static std::unique_ptr<campion::network::HitsWorkspace> create();

  /**
   * Finds the hubs and authorities of `graph`, where A counts links as PageRank
   * does, so the hubs equal the authorities.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::network::Hits>, campion::network::NetworkError> solve(const campion::graph::Graph& graph, campion::network::HitsOptions options);

  /**
   * Finds the hubs and authorities of `graph`, along each edge from its source to
   * its target.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::network::Hits>, campion::network::NetworkError> solve(const campion::graph::Digraph& graph, campion::network::HitsOptions options);

    inline const campion::network::capi::HitsWorkspace* AsFFI() const;
    inline campion::network::capi::HitsWorkspace* AsFFI();
    inline static const campion::network::HitsWorkspace* FromFFI(const campion::network::capi::HitsWorkspace* ptr);
    inline static campion::network::HitsWorkspace* FromFFI(campion::network::capi::HitsWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    HitsWorkspace() = delete;
    HitsWorkspace(const campion::network::HitsWorkspace&) = delete;
    HitsWorkspace(campion::network::HitsWorkspace&&) noexcept = delete;
    HitsWorkspace operator=(const campion::network::HitsWorkspace&) = delete;
    HitsWorkspace operator=(campion::network::HitsWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_network_HitsWorkspace_D_HPP
