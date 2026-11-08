#ifndef CAMPION_path_search_Float64ShortestPathsOutcome_D_HPP
#define CAMPION_path_search_Float64ShortestPathsOutcome_D_HPP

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
    struct Float64ShortestPathsOutcome;
} // namespace capi
} // namespace

namespace campion::path_search {
/**
 * The shortest paths from a source, or a cycle. After `Optimal`,
 * `cycle_edges` is empty and `cycle_start` zero. After a cycle, only
 * `cycle_start` and `cycle_edges` have meaning.
 */
class Float64ShortestPathsOutcome {
public:

  inline campion::path_search::PathStatus status() const;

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

  /**
   * A node on the cycle.
   */
  inline uint32_t cycle_start() const;

  /**
   * The edges of the cycle in order, from `cycle_start` back to it.
   */
  inline campion::diplomat::span<const uint32_t> cycle_edges() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::path_search::capi::Float64ShortestPathsOutcome* AsFFI() const;
    inline campion::path_search::capi::Float64ShortestPathsOutcome* AsFFI();
    inline static const campion::path_search::Float64ShortestPathsOutcome* FromFFI(const campion::path_search::capi::Float64ShortestPathsOutcome* ptr);
    inline static campion::path_search::Float64ShortestPathsOutcome* FromFFI(campion::path_search::capi::Float64ShortestPathsOutcome* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64ShortestPathsOutcome() = delete;
    Float64ShortestPathsOutcome(const campion::path_search::Float64ShortestPathsOutcome&) = delete;
    Float64ShortestPathsOutcome(campion::path_search::Float64ShortestPathsOutcome&&) noexcept = delete;
    Float64ShortestPathsOutcome operator=(const campion::path_search::Float64ShortestPathsOutcome&) = delete;
    Float64ShortestPathsOutcome operator=(campion::path_search::Float64ShortestPathsOutcome&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_path_search_Float64ShortestPathsOutcome_D_HPP
