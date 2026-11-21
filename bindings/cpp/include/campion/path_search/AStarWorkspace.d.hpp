#ifndef CAMPION_path_search_AStarWorkspace_D_HPP
#define CAMPION_path_search_AStarWorkspace_D_HPP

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
namespace capi { struct AStarWorkspace; }
class AStarWorkspace;
class PathError;
class QueryStatus;
} // namespace path_search
} // namespace campion



namespace campion::path_search {
namespace capi {
    struct AStarWorkspace;
} // namespace capi
} // namespace

namespace campion::path_search {
/**
 * The buffers of an A* query and its last answer, reused between queries. Once it has
 * answered a query, a query with no more nodes and no more arcs to search allocates
 * nothing. A directed edge gives one arc to search and an undirected edge two. Before
 * the first query, `distance` is `campion::graph::INF` and `path` is empty.
 */
class AStarWorkspace {
public:

  inline static std::unique_ptr<campion::path_search::AStarWorkspace> create();

  /**
   * Finds a shortest path from `source` to `target` by A* search, along each edge
   * from its first end to its second, and replaces the previous answer with it.
   * `weights` has one weight per edge, indexed by edge id, none of them negative.
   * `heuristic` has one estimate per node of its distance to `target`, from 0 to
   * 2^62 - 1, and must be consistent: `h[u] <= w + h[v]` for every edge of finite
   * weight w from u to v. Zero everywhere is consistent.
   */
  inline campion::diplomat::result<campion::path_search::QueryStatus, campion::path_search::PathError> query(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> weights, uint32_t source, uint32_t target, campion::diplomat::span<const int64_t> heuristic);

  /**
   * Finds a shortest path as the directed overload does, but along each edge either
   * way, so the heuristic must be consistent both ways.
   */
  inline campion::diplomat::result<campion::path_search::QueryStatus, campion::path_search::PathError> query(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> weights, uint32_t source, uint32_t target, campion::diplomat::span<const int64_t> heuristic);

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

    inline const campion::path_search::capi::AStarWorkspace* AsFFI() const;
    inline campion::path_search::capi::AStarWorkspace* AsFFI();
    inline static const campion::path_search::AStarWorkspace* FromFFI(const campion::path_search::capi::AStarWorkspace* ptr);
    inline static campion::path_search::AStarWorkspace* FromFFI(campion::path_search::capi::AStarWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    AStarWorkspace() = delete;
    AStarWorkspace(const campion::path_search::AStarWorkspace&) = delete;
    AStarWorkspace(campion::path_search::AStarWorkspace&&) noexcept = delete;
    AStarWorkspace operator=(const campion::path_search::AStarWorkspace&) = delete;
    AStarWorkspace operator=(campion::path_search::AStarWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_path_search_AStarWorkspace_D_HPP
