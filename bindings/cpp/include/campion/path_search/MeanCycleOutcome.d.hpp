#ifndef CAMPION_path_search_MeanCycleOutcome_D_HPP
#define CAMPION_path_search_MeanCycleOutcome_D_HPP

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
class CycleStatus;
} // namespace path_search
} // namespace campion



namespace campion::path_search {
namespace capi {
    struct MeanCycleOutcome;
} // namespace capi
} // namespace

namespace campion::path_search {
/**
 * A cycle of least mean, or a topological order. After `Optimal`, the mean is
 * `weight` over `arcs`, the cycle's own weight and number of edges, and `order` is
 * empty. After `Infeasible`, only `order` has meaning.
 */
class MeanCycleOutcome {
public:

  inline campion::path_search::CycleStatus status() const;

  /**
   * The total weight of the cycle.
   */
  inline int64_t weight() const;

  /**
   * The number of edges of the cycle.
   */
  inline uint32_t arcs() const;

  /**
   * A node on the cycle.
   */
  inline uint32_t cycle_start() const;

  /**
   * The edges of the cycle in order, from `cycle_start` back to it.
   */
  inline campion::diplomat::span<const uint32_t> cycle_edges() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * A potential d per node: every edge from u to v of finite weight w has
   * `d[v] <= d[u] + arcs * w - weight`, so no cycle has a lower mean.
   */
  inline campion::diplomat::span<const int64_t> potentials() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Every node once, with every edge of finite weight from an earlier node to a
   * later one.
   */
  inline campion::diplomat::span<const uint32_t> order() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::path_search::capi::MeanCycleOutcome* AsFFI() const;
    inline campion::path_search::capi::MeanCycleOutcome* AsFFI();
    inline static const campion::path_search::MeanCycleOutcome* FromFFI(const campion::path_search::capi::MeanCycleOutcome* ptr);
    inline static campion::path_search::MeanCycleOutcome* FromFFI(campion::path_search::capi::MeanCycleOutcome* ptr);
    inline static void operator delete(void* ptr);
private:
    MeanCycleOutcome() = delete;
    MeanCycleOutcome(const campion::path_search::MeanCycleOutcome&) = delete;
    MeanCycleOutcome(campion::path_search::MeanCycleOutcome&&) noexcept = delete;
    MeanCycleOutcome operator=(const campion::path_search::MeanCycleOutcome&) = delete;
    MeanCycleOutcome operator=(campion::path_search::MeanCycleOutcome&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_path_search_MeanCycleOutcome_D_HPP
