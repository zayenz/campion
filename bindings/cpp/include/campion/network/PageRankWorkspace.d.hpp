#ifndef CAMPION_network_PageRankWorkspace_D_HPP
#define CAMPION_network_PageRankWorkspace_D_HPP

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
namespace capi { struct PageRank; }
class PageRank;
namespace capi { struct PageRankWorkspace; }
class PageRankWorkspace;
struct PageRankOptions;
class NetworkError;
} // namespace network
} // namespace campion



namespace campion::network {
namespace capi {
    struct PageRankWorkspace;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * The buffers of PageRank's power iteration, reused between solves.
 */
class PageRankWorkspace {
public:

  inline static std::unique_ptr<campion::network::PageRankWorkspace> create();

  /**
   * Finds the PageRank scores of `graph`, whose edges each count as a link both
   * ways, a self-loop as one link. `personalisation` has one non-negative weight
   * per node, summing to one, or is absent for the uniform jump.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::network::PageRank>, campion::network::NetworkError> solve(const campion::graph::Graph& graph, campion::network::PageRankOptions options, std::optional<campion::diplomat::span<const double>> personalisation);

  /**
   * Finds the PageRank scores of `graph`, whose edges each count as a link from
   * their source to their target.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::network::PageRank>, campion::network::NetworkError> solve(const campion::graph::Digraph& graph, campion::network::PageRankOptions options, std::optional<campion::diplomat::span<const double>> personalisation);

    inline const campion::network::capi::PageRankWorkspace* AsFFI() const;
    inline campion::network::capi::PageRankWorkspace* AsFFI();
    inline static const campion::network::PageRankWorkspace* FromFFI(const campion::network::capi::PageRankWorkspace* ptr);
    inline static campion::network::PageRankWorkspace* FromFFI(campion::network::capi::PageRankWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    PageRankWorkspace() = delete;
    PageRankWorkspace(const campion::network::PageRankWorkspace&) = delete;
    PageRankWorkspace(campion::network::PageRankWorkspace&&) noexcept = delete;
    PageRankWorkspace operator=(const campion::network::PageRankWorkspace&) = delete;
    PageRankWorkspace operator=(campion::network::PageRankWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_network_PageRankWorkspace_D_HPP
