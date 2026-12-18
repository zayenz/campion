#ifndef CAMPION_graph_Float64BottleneckAssignment_D_HPP
#define CAMPION_graph_Float64BottleneckAssignment_D_HPP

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
class AssignmentStatus;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct Float64BottleneckAssignment;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * The outcome of a bottleneck assignment. After an infeasible solve,
 * `edges` is empty and `bottleneck` is zero.
 *
 * Only comparisons touch the costs, so the result is exact on `double` too.
 */
class Float64BottleneckAssignment {
public:

  inline campion::graph::AssignmentStatus status() const;

  /**
   * The chosen edges, in ascending id order.
   */
  inline campion::diplomat::span<const uint32_t> edges() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The largest cost of `edges`, or zero if the smaller side is empty.
   */
  inline double bottleneck() const;

  /**
   * Nodes of the smaller side, in ascending id order, with fewer
   * neighbours than members. After an optimal solve that counts only the
   * pairs that cost less than `bottleneck`, which proves that no
   * assignment has a smaller largest cost, and after an infeasible one it
   * counts every finite pair.
   */
  inline campion::diplomat::span<const uint32_t> violator() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::graph::capi::Float64BottleneckAssignment* AsFFI() const;
    inline campion::graph::capi::Float64BottleneckAssignment* AsFFI();
    inline static const campion::graph::Float64BottleneckAssignment* FromFFI(const campion::graph::capi::Float64BottleneckAssignment* ptr);
    inline static campion::graph::Float64BottleneckAssignment* FromFFI(campion::graph::capi::Float64BottleneckAssignment* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64BottleneckAssignment() = delete;
    Float64BottleneckAssignment(const campion::graph::Float64BottleneckAssignment&) = delete;
    Float64BottleneckAssignment(campion::graph::Float64BottleneckAssignment&&) noexcept = delete;
    Float64BottleneckAssignment operator=(const campion::graph::Float64BottleneckAssignment&) = delete;
    Float64BottleneckAssignment operator=(campion::graph::Float64BottleneckAssignment&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Float64BottleneckAssignment_D_HPP
