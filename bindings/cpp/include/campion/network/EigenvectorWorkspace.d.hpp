#ifndef CAMPION_network_EigenvectorWorkspace_D_HPP
#define CAMPION_network_EigenvectorWorkspace_D_HPP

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
namespace capi { struct Eigenvector; }
class Eigenvector;
namespace capi { struct EigenvectorWorkspace; }
class EigenvectorWorkspace;
struct EigenvectorOptions;
class NetworkError;
} // namespace network
} // namespace campion



namespace campion::network {
namespace capi {
    struct EigenvectorWorkspace;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * The buffers of eigenvector centrality's power iteration, reused between solves.
 */
class EigenvectorWorkspace {
public:

  inline static std::unique_ptr<campion::network::EigenvectorWorkspace> create();

  /**
   * Finds the eigenvector centrality of the connected `graph` by power iteration
   * on A + I, where A counts links as PageRank does.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::network::Eigenvector>, campion::network::NetworkError> solve(const campion::graph::Graph& graph, campion::network::EigenvectorOptions options);

    inline const campion::network::capi::EigenvectorWorkspace* AsFFI() const;
    inline campion::network::capi::EigenvectorWorkspace* AsFFI();
    inline static const campion::network::EigenvectorWorkspace* FromFFI(const campion::network::capi::EigenvectorWorkspace* ptr);
    inline static campion::network::EigenvectorWorkspace* FromFFI(campion::network::capi::EigenvectorWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    EigenvectorWorkspace() = delete;
    EigenvectorWorkspace(const campion::network::EigenvectorWorkspace&) = delete;
    EigenvectorWorkspace(campion::network::EigenvectorWorkspace&&) noexcept = delete;
    EigenvectorWorkspace operator=(const campion::network::EigenvectorWorkspace&) = delete;
    EigenvectorWorkspace operator=(campion::network::EigenvectorWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_network_EigenvectorWorkspace_D_HPP
