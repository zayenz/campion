#ifndef CAMPION_network_EccentricityWorkspace_D_HPP
#define CAMPION_network_EccentricityWorkspace_D_HPP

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
namespace capi { struct Eccentricities; }
class Eccentricities;
namespace capi { struct EccentricityWorkspace; }
class EccentricityWorkspace;
class NetworkError;
} // namespace network
} // namespace campion



namespace campion::network {
namespace capi {
    struct EccentricityWorkspace;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * The buffers of the eccentricity solve, reused between solves.
 */
class EccentricityWorkspace {
public:

  inline static std::unique_ptr<campion::network::EccentricityWorkspace> create();

  /**
   * Finds every node's eccentricity in `graph` by Takes-Kosters bounding, with
   * distances as `DiameterWorkspace::solve` takes them.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::network::Eccentricities>, campion::network::NetworkError> solve(const campion::graph::Graph& graph, std::optional<campion::diplomat::span<const int64_t>> weights);

  /**
   * Finds every node's eccentricity in `graph` by a search from every node.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::network::Eccentricities>, campion::network::NetworkError> solve(const campion::graph::Digraph& graph, std::optional<campion::diplomat::span<const int64_t>> weights);

    inline const campion::network::capi::EccentricityWorkspace* AsFFI() const;
    inline campion::network::capi::EccentricityWorkspace* AsFFI();
    inline static const campion::network::EccentricityWorkspace* FromFFI(const campion::network::capi::EccentricityWorkspace* ptr);
    inline static campion::network::EccentricityWorkspace* FromFFI(campion::network::capi::EccentricityWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    EccentricityWorkspace() = delete;
    EccentricityWorkspace(const campion::network::EccentricityWorkspace&) = delete;
    EccentricityWorkspace(campion::network::EccentricityWorkspace&&) noexcept = delete;
    EccentricityWorkspace operator=(const campion::network::EccentricityWorkspace&) = delete;
    EccentricityWorkspace operator=(campion::network::EccentricityWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_network_EccentricityWorkspace_D_HPP
