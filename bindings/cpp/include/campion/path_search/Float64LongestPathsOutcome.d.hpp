#ifndef CAMPION_path_search_Float64LongestPathsOutcome_D_HPP
#define CAMPION_path_search_Float64LongestPathsOutcome_D_HPP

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
namespace path_search {
class PathStatus;
} // namespace path_search
} // namespace campion



namespace campion::path_search {
namespace capi {
    struct Float64LongestPathsOutcome;
} // namespace capi
} // namespace

namespace campion::path_search {
/**
 * The longest paths from a source in a graph with no cycle, or a cycle, as
 * the shortest-paths outcome holds them.
 */
class Float64LongestPathsOutcome {
public:

  inline campion::path_search::PathStatus status() const;

  /**
   * Per node, the length of a longest path from the source, or the
   * negated infinite weight if the source cannot reach it:
   * `-campion::graph::INF` in `int64_t`, and negative infinity in `double`.
   */
  inline campion::diplomat::span<const double> lengths() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Per node, the edge by which a longest path enters it, or -1 for the
   * source and for a node the source cannot reach.
   */
  inline campion::diplomat::span<const int64_t> parents() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * A node on the cycle.
   */
  inline uint32_t cycle_start() const;

  /**
   * The edges of the cycle in order, from `cycle_start` back to it.
   */
  inline campion::diplomat::span<const uint32_t> cycle_edges() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::path_search::capi::Float64LongestPathsOutcome* AsFFI() const;
    inline campion::path_search::capi::Float64LongestPathsOutcome* AsFFI();
    inline static const campion::path_search::Float64LongestPathsOutcome* FromFFI(const campion::path_search::capi::Float64LongestPathsOutcome* ptr);
    inline static campion::path_search::Float64LongestPathsOutcome* FromFFI(campion::path_search::capi::Float64LongestPathsOutcome* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64LongestPathsOutcome() = delete;
    Float64LongestPathsOutcome(const campion::path_search::Float64LongestPathsOutcome&) = delete;
    Float64LongestPathsOutcome(campion::path_search::Float64LongestPathsOutcome&&) noexcept = delete;
    Float64LongestPathsOutcome operator=(const campion::path_search::Float64LongestPathsOutcome&) = delete;
    Float64LongestPathsOutcome operator=(campion::path_search::Float64LongestPathsOutcome&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_path_search_Float64LongestPathsOutcome_D_HPP
