#ifndef CAMPION_path_search_BidirectionalWorkspace_D_HPP
#define CAMPION_path_search_BidirectionalWorkspace_D_HPP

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
namespace path_search {
namespace capi { struct BidirectionalWorkspace; }
class BidirectionalWorkspace;
class PathError;
class QueryStatus;
} // namespace path_search
} // namespace campion



namespace campion::path_search {
namespace capi {
    struct BidirectionalWorkspace;
} // namespace capi
} // namespace

namespace campion::path_search {
/**
 * The buffers of a bidirectional Dijkstra query and its last answer, reused between
 * queries, as an `AStarWorkspace` reuses its own.
 */
class BidirectionalWorkspace {
public:

  inline static std::unique_ptr<campion::path_search::BidirectionalWorkspace> create();

  /**
   * Finds a shortest path from `source` to `target` by bidirectional Dijkstra, along
   * each edge from its first end to its second, and replaces the previous answer
   * with it. `weights` has one weight per edge, indexed by edge id, none of them
   * negative. Of several shortest paths, the one it gives can differ from A*'s.
   */
  inline campion::diplomat::result<campion::path_search::QueryStatus, campion::path_search::PathError> query(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> weights, uint32_t source, uint32_t target);

  /**
   * Finds a shortest path as the directed overload does, but along each edge either
   * way.
   */
  inline campion::diplomat::result<campion::path_search::QueryStatus, campion::path_search::PathError> query(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> weights, uint32_t source, uint32_t target);

  /**
   * The distance of the last answer, or `campion::graph::INF` if its target is
   * unreachable.
   */
  inline int64_t distance() const;

  /**
   * The edges of the last answer's path, from the source to the target: a simple
   * path whose weights add up to `distance`. It is empty if the target is
   * unreachable or is the source.
   */
  inline campion::diplomat::span<const uint32_t> path() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::path_search::capi::BidirectionalWorkspace* AsFFI() const;
    inline campion::path_search::capi::BidirectionalWorkspace* AsFFI();
    inline static const campion::path_search::BidirectionalWorkspace* FromFFI(const campion::path_search::capi::BidirectionalWorkspace* ptr);
    inline static campion::path_search::BidirectionalWorkspace* FromFFI(campion::path_search::capi::BidirectionalWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    BidirectionalWorkspace() = delete;
    BidirectionalWorkspace(const campion::path_search::BidirectionalWorkspace&) = delete;
    BidirectionalWorkspace(campion::path_search::BidirectionalWorkspace&&) noexcept = delete;
    BidirectionalWorkspace operator=(const campion::path_search::BidirectionalWorkspace&) = delete;
    BidirectionalWorkspace operator=(campion::path_search::BidirectionalWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_path_search_BidirectionalWorkspace_D_HPP
