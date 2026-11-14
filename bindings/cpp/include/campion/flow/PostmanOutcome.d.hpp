#ifndef CAMPION_flow_PostmanOutcome_D_HPP
#define CAMPION_flow_PostmanOutcome_D_HPP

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
    struct PostmanOutcome;
} // namespace capi
} // namespace

namespace campion::flow {
/**
 * A shortest closed walk over every edge, or a set of nodes that proves there is
 * none. After `Optimal`, `inside` is empty. After `Infeasible`, only `inside` has
 * meaning.
 */
class PostmanOutcome {
public:

  inline campion::flow::FlowStatus status() const;

  /**
   * The arc ids of the walk in order, each starting where the one before it ends,
   * and the last ending where the first starts. Arc `2e` runs along edge `e` from
   * its first end to its second, and arc `2e + 1` back, on a `Graph` only.
   */
  inline campion::diplomat::span<const uint32_t> walk() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The total weight of the walk.
   */
  inline int64_t weight() const;

  /**
   * Per node, whether it is in a set that no edge leaves, with edges at it and
   * away from it.
   */
  inline campion::diplomat::span<const bool> inside() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::flow::capi::PostmanOutcome* AsFFI() const;
    inline campion::flow::capi::PostmanOutcome* AsFFI();
    inline static const campion::flow::PostmanOutcome* FromFFI(const campion::flow::capi::PostmanOutcome* ptr);
    inline static campion::flow::PostmanOutcome* FromFFI(campion::flow::capi::PostmanOutcome* ptr);
    inline static void operator delete(void* ptr);
private:
    PostmanOutcome() = delete;
    PostmanOutcome(const campion::flow::PostmanOutcome&) = delete;
    PostmanOutcome(campion::flow::PostmanOutcome&&) noexcept = delete;
    PostmanOutcome operator=(const campion::flow::PostmanOutcome&) = delete;
    PostmanOutcome operator=(campion::flow::PostmanOutcome&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_flow_PostmanOutcome_D_HPP
