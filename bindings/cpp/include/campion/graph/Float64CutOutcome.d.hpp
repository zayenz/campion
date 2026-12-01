#ifndef CAMPION_graph_Float64CutOutcome_D_HPP
#define CAMPION_graph_Float64CutOutcome_D_HPP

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
class CutStatus;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct Float64CutOutcome;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * The outcome of a global minimum cut. After an optimal solve,
 * `infinite_edges` is empty. After an infeasible one, `side` is empty
 * and `value` is zero.
 *
 * On `double` the cut is minimum only up to rounding. It is a true
 * minimum, and its value exact, when the weights are integers and T,
 * as `CutError::Overflow` defines it, is below 2^53.
 */
class Float64CutOutcome {
public:

  inline campion::graph::CutStatus status() const;

  /**
   * Per node, whether it is on the side of the cut that the crossing
   * edges enter. On a `Graph` this is the side that does not hold
   * node 0.
   */
  inline campion::diplomat::span<const bool> side() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The total weight of the edges that cross the cut, summed in
   * ascending edge id order.
   */
  inline double value() const;

  /**
   * Infinite edges, in ascending id order, along which every node
   * reaches every other, along their forward arcs on a `Digraph`. On a
   * `Graph` they form a spanning tree.
   */
  inline campion::diplomat::span<const uint32_t> infinite_edges() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::graph::capi::Float64CutOutcome* AsFFI() const;
    inline campion::graph::capi::Float64CutOutcome* AsFFI();
    inline static const campion::graph::Float64CutOutcome* FromFFI(const campion::graph::capi::Float64CutOutcome* ptr);
    inline static campion::graph::Float64CutOutcome* FromFFI(campion::graph::capi::Float64CutOutcome* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64CutOutcome() = delete;
    Float64CutOutcome(const campion::graph::Float64CutOutcome&) = delete;
    Float64CutOutcome(campion::graph::Float64CutOutcome&&) noexcept = delete;
    Float64CutOutcome operator=(const campion::graph::Float64CutOutcome&) = delete;
    Float64CutOutcome operator=(campion::graph::Float64CutOutcome&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Float64CutOutcome_D_HPP
