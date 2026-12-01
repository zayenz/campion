#ifndef CAMPION_graph_CirculationOutcome_D_HPP
#define CAMPION_graph_CirculationOutcome_D_HPP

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
class CirculationStatus;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct CirculationOutcome;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * A feasible flow, or a barrier that proves that none exists.
 */
class CirculationOutcome {
public:

  inline campion::graph::CirculationStatus status() const;

  /**
   * Per edge, the flow along it, which lies between its lower bound and its
   * capacity, or empty for a barrier.
   */
  inline campion::diplomat::span<const int64_t> flows() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The barrier's nodes, in ascending order, or empty for a flow. Their
   * requirement, the negative of their total supply, exceeds the capacities of
   * the edges entering them less the lower bounds of the edges leaving them.
   */
  inline campion::diplomat::span<const uint32_t> barrier() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::graph::capi::CirculationOutcome* AsFFI() const;
    inline campion::graph::capi::CirculationOutcome* AsFFI();
    inline static const campion::graph::CirculationOutcome* FromFFI(const campion::graph::capi::CirculationOutcome* ptr);
    inline static campion::graph::CirculationOutcome* FromFFI(campion::graph::capi::CirculationOutcome* ptr);
    inline static void operator delete(void* ptr);
private:
    CirculationOutcome() = delete;
    CirculationOutcome(const campion::graph::CirculationOutcome&) = delete;
    CirculationOutcome(campion::graph::CirculationOutcome&&) noexcept = delete;
    CirculationOutcome operator=(const campion::graph::CirculationOutcome&) = delete;
    CirculationOutcome operator=(campion::graph::CirculationOutcome&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_CirculationOutcome_D_HPP
