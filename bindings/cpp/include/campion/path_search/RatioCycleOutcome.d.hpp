#ifndef CAMPION_path_search_RatioCycleOutcome_D_HPP
#define CAMPION_path_search_RatioCycleOutcome_D_HPP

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
    struct RatioCycleOutcome;
} // namespace capi
} // namespace

namespace campion::path_search {
/**
 * A cycle of least ratio, or a topological order. After `Optimal`, the ratio is
 * `weight` over `time`, the cycle's own totals, and `order` is empty. After
 * `Infeasible`, only `order` has meaning.
 */
class RatioCycleOutcome {
public:

  inline campion::path_search::CycleStatus status() const;

  /**
   * The total weight of the cycle.
   */
  inline int64_t weight() const;

  /**
   * The total time of the cycle, which is positive.
   */
  inline int64_t time() const;

  /**
   * A node on the cycle.
   */
  inline uint32_t cycle_start() const;

  /**
   * The edges of the cycle in order, from `cycle_start` back to it.
   */
  inline campion::diplomat::span<const uint32_t> cycle_edges() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * A potential d per node: every edge from u to v of finite weight w and time t
   * has `d[v] <= d[u] + time * w - weight * t`, so no cycle has a lower ratio.
   */
  inline campion::diplomat::span<const int64_t> potentials() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Every node once, with every edge of finite weight from an earlier node to a
   * later one.
   */
  inline campion::diplomat::span<const uint32_t> order() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::path_search::capi::RatioCycleOutcome* AsFFI() const;
    inline campion::path_search::capi::RatioCycleOutcome* AsFFI();
    inline static const campion::path_search::RatioCycleOutcome* FromFFI(const campion::path_search::capi::RatioCycleOutcome* ptr);
    inline static campion::path_search::RatioCycleOutcome* FromFFI(campion::path_search::capi::RatioCycleOutcome* ptr);
    inline static void operator delete(void* ptr);
private:
    RatioCycleOutcome() = delete;
    RatioCycleOutcome(const campion::path_search::RatioCycleOutcome&) = delete;
    RatioCycleOutcome(campion::path_search::RatioCycleOutcome&&) noexcept = delete;
    RatioCycleOutcome operator=(const campion::path_search::RatioCycleOutcome&) = delete;
    RatioCycleOutcome operator=(campion::path_search::RatioCycleOutcome&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_path_search_RatioCycleOutcome_D_HPP
