#ifndef CAMPION_flow_Int64FlowOutcome_D_HPP
#define CAMPION_flow_Int64FlowOutcome_D_HPP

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
namespace flow {
class FlowStatus;
} // namespace flow
} // namespace campion



namespace campion::flow {
namespace capi {
    struct Int64FlowOutcome;
} // namespace capi
} // namespace

namespace campion::flow {
/**
 * An optimal flow, a cut that proves the network infeasible, or a feasible
 * flow and a negative cycle that prove it unbounded. After `Optimal`,
 * `flows`, `potentials` and `cost` have meaning, after `Infeasible` only
 * `inside`, and after `Unbounded` only `flows` and `cycle`. The others are
 * empty or zero.
 */
class Int64FlowOutcome {
public:

  inline campion::flow::FlowStatus status() const;

  /**
   * Per edge, its flow, indexed by edge id.
   */
  inline campion::diplomat::span<const int64_t> flows() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Per node, its potential, under which no residual arc has a negative
   * reduced cost.
   */
  inline campion::diplomat::span<const int64_t> potentials() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The total cost of the flow, summed in ascending edge id order.
   */
  inline int64_t cost() const;

  /**
   * Per node, whether it is in a set whose net demand exceeds what can
   * enter it.
   */
  inline campion::diplomat::span<const bool> inside() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The edge ids of a cycle of infinite edges of negative total cost, in
   * cycle order.
   */
  inline campion::diplomat::span<const uint32_t> cycle() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::flow::capi::Int64FlowOutcome* AsFFI() const;
    inline campion::flow::capi::Int64FlowOutcome* AsFFI();
    inline static const campion::flow::Int64FlowOutcome* FromFFI(const campion::flow::capi::Int64FlowOutcome* ptr);
    inline static campion::flow::Int64FlowOutcome* FromFFI(campion::flow::capi::Int64FlowOutcome* ptr);
    inline static void operator delete(void* ptr);
private:
    Int64FlowOutcome() = delete;
    Int64FlowOutcome(const campion::flow::Int64FlowOutcome&) = delete;
    Int64FlowOutcome(campion::flow::Int64FlowOutcome&&) noexcept = delete;
    Int64FlowOutcome operator=(const campion::flow::Int64FlowOutcome&) = delete;
    Int64FlowOutcome operator=(campion::flow::Int64FlowOutcome&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_flow_Int64FlowOutcome_D_HPP
