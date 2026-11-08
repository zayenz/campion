#ifndef CAMPION_path_search_Float64AllPairsOutcome_D_HPP
#define CAMPION_path_search_Float64AllPairsOutcome_D_HPP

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
    struct Float64AllPairsOutcome;
} // namespace capi
} // namespace

namespace campion::path_search {
/**
 * The shortest paths between every pair of nodes, or a negative cycle. With n
 * the node count, entry `s * n + t` of `distances` and `parents` is for the
 * path from `s` to `t`. After `NegativeCycle`, only `cycle_start` and
 * `cycle_edges` have meaning.
 */
class Float64AllPairsOutcome {
public:

  inline campion::path_search::PathStatus status() const;

  /**
   * The n × n distances, row by row, with the infinite weight where `s`
   * cannot reach `t`.
   */
  inline campion::diplomat::span<const double> distances() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The n × n parents, row by row: the edge by which a shortest path from
   * `s` enters `t`, or -1 where `t` is `s` or `s` cannot reach it.
   */
  inline campion::diplomat::span<const int64_t> parents() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * A node on the negative cycle.
   */
  inline uint32_t cycle_start() const;

  /**
   * The edges of the negative cycle in order, from `cycle_start` back to it.
   */
  inline campion::diplomat::span<const uint32_t> cycle_edges() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::path_search::capi::Float64AllPairsOutcome* AsFFI() const;
    inline campion::path_search::capi::Float64AllPairsOutcome* AsFFI();
    inline static const campion::path_search::Float64AllPairsOutcome* FromFFI(const campion::path_search::capi::Float64AllPairsOutcome* ptr);
    inline static campion::path_search::Float64AllPairsOutcome* FromFFI(campion::path_search::capi::Float64AllPairsOutcome* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64AllPairsOutcome() = delete;
    Float64AllPairsOutcome(const campion::path_search::Float64AllPairsOutcome&) = delete;
    Float64AllPairsOutcome(campion::path_search::Float64AllPairsOutcome&&) noexcept = delete;
    Float64AllPairsOutcome operator=(const campion::path_search::Float64AllPairsOutcome&) = delete;
    Float64AllPairsOutcome operator=(campion::path_search::Float64AllPairsOutcome&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_path_search_Float64AllPairsOutcome_D_HPP
