#ifndef CAMPION_graph_Float64PerfectMatchingOutcome_D_HPP
#define CAMPION_graph_Float64PerfectMatchingOutcome_D_HPP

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
namespace capi { struct Float64Duals; }
class Float64Duals;
class PerfectMatchingStatus;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct Float64PerfectMatchingOutcome;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * The outcome of a minimum weight perfect matching. After an optimal
 * solve, `barrier` is empty. After an infeasible one, only `barrier` has
 * meaning.
 *
 * The status is exact on `double` too, because it counts nodes, and an
 * optimal matching is always perfect. On `double` its weight can fall
 * short of the least, as the workspace says, and where rounding left the
 * solve short of perfect, its duals need not prove the matching.
 */
class Float64PerfectMatchingOutcome {
public:

  inline campion::graph::PerfectMatchingStatus status() const;

  /**
   * Per node, the arc id of its mate, as `MatchingWorkspace::mates`
   * describes.
   */
  inline campion::diplomat::span<const int64_t> mates() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The matched edges, in ascending id order.
   */
  inline campion::diplomat::span<const uint32_t> edges() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The total weight of `edges`, summed in ascending id order.
   */
  inline double weight() const;

  /**
   * Duals of the negated weights, which prove the matching a lightest
   * perfect one, on `double` only as the outcome says.
   */
  inline std::unique_ptr<campion::graph::Float64Duals> duals() const;

  /**
   * The Gallai-Edmonds set of the finite edges, in ascending id order.
   */
  inline campion::diplomat::span<const uint32_t> barrier() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::graph::capi::Float64PerfectMatchingOutcome* AsFFI() const;
    inline campion::graph::capi::Float64PerfectMatchingOutcome* AsFFI();
    inline static const campion::graph::Float64PerfectMatchingOutcome* FromFFI(const campion::graph::capi::Float64PerfectMatchingOutcome* ptr);
    inline static campion::graph::Float64PerfectMatchingOutcome* FromFFI(campion::graph::capi::Float64PerfectMatchingOutcome* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64PerfectMatchingOutcome() = delete;
    Float64PerfectMatchingOutcome(const campion::graph::Float64PerfectMatchingOutcome&) = delete;
    Float64PerfectMatchingOutcome(campion::graph::Float64PerfectMatchingOutcome&&) noexcept = delete;
    Float64PerfectMatchingOutcome operator=(const campion::graph::Float64PerfectMatchingOutcome&) = delete;
    Float64PerfectMatchingOutcome operator=(campion::graph::Float64PerfectMatchingOutcome&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Float64PerfectMatchingOutcome_D_HPP
