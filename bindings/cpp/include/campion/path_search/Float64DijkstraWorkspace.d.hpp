#ifndef CAMPION_path_search_Float64DijkstraWorkspace_D_HPP
#define CAMPION_path_search_Float64DijkstraWorkspace_D_HPP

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
namespace capi { struct Float64DijkstraWorkspace; }
class Float64DijkstraWorkspace;
class PathError;
} // namespace path_search
} // namespace campion



namespace campion::path_search {
namespace capi {
    struct Float64DijkstraWorkspace;
} // namespace capi
} // namespace

namespace campion::path_search {
/**
 * The buffers of Dijkstra's algorithm and its last result, reused between
 * solves. Once it has solved an instance, a solve with no more nodes and no
 * more arcs to search allocates nothing, whatever the weights. A directed edge
 * gives one arc to search and an undirected edge two. Before the first solve
 * every result is empty.
 *
 * On `double` each distance is the least sum along a path in the arithmetic of
 * `double`. It is the exact distance when the weights are integers and
 * (n - 1)W, with W the largest finite weight, is at most 2^53.
 */
class Float64DijkstraWorkspace {
public:

  inline static std::unique_ptr<campion::path_search::Float64DijkstraWorkspace> create();

  /**
   * Finds the shortest paths from `source` to every node with Dijkstra's
   * algorithm, along each edge from its first end to its second. `weights`
   * has one weight per edge, indexed by edge id, none of them negative.
   */
  inline campion::diplomat::result<std::monostate, campion::path_search::PathError> shortest_paths(const campion::graph::Digraph& graph, campion::diplomat::span<const double> weights, uint32_t source);

  /**
   * Finds the shortest paths as the directed overload does, but along each
   * edge either way.
   */
  inline campion::diplomat::result<std::monostate, campion::path_search::PathError> shortest_paths(const campion::graph::Graph& graph, campion::diplomat::span<const double> weights, uint32_t source);

  /**
   * Per node, its distance from the source, or the infinite weight if the
   * source cannot reach it.
   */
  inline campion::diplomat::span<const double> distances() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Per node, the edge by which a shortest path enters it, or -1 for the
   * source and for a node the source cannot reach.
   */
  inline campion::diplomat::span<const int64_t> parents() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::path_search::capi::Float64DijkstraWorkspace* AsFFI() const;
    inline campion::path_search::capi::Float64DijkstraWorkspace* AsFFI();
    inline static const campion::path_search::Float64DijkstraWorkspace* FromFFI(const campion::path_search::capi::Float64DijkstraWorkspace* ptr);
    inline static campion::path_search::Float64DijkstraWorkspace* FromFFI(campion::path_search::capi::Float64DijkstraWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64DijkstraWorkspace() = delete;
    Float64DijkstraWorkspace(const campion::path_search::Float64DijkstraWorkspace&) = delete;
    Float64DijkstraWorkspace(campion::path_search::Float64DijkstraWorkspace&&) noexcept = delete;
    Float64DijkstraWorkspace operator=(const campion::path_search::Float64DijkstraWorkspace&) = delete;
    Float64DijkstraWorkspace operator=(campion::path_search::Float64DijkstraWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_path_search_Float64DijkstraWorkspace_D_HPP
