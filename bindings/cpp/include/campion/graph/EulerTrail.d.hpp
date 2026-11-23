#ifndef CAMPION_graph_EulerTrail_D_HPP
#define CAMPION_graph_EulerTrail_D_HPP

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
class EulerStatus;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct EulerTrail;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * An Euler trail as its arcs in order, or the obstruction that proves none exists.
 */
class EulerTrail {
public:

  inline campion::graph::EulerStatus status() const;

  /**
   * The arcs of a circuit or trail, in order, or empty for an obstruction. Arc
   * `2e` traverses edge `e` from its first end to its second, and `2e + 1` back.
   */
  inline campion::diplomat::span<const uint32_t> arcs() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The nodes of an obstruction: the unbalanced nodes in ascending order, or the
   * two disconnected nodes. It is empty for a circuit or trail.
   */
  inline campion::diplomat::span<const uint32_t> nodes() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::graph::capi::EulerTrail* AsFFI() const;
    inline campion::graph::capi::EulerTrail* AsFFI();
    inline static const campion::graph::EulerTrail* FromFFI(const campion::graph::capi::EulerTrail* ptr);
    inline static campion::graph::EulerTrail* FromFFI(campion::graph::capi::EulerTrail* ptr);
    inline static void operator delete(void* ptr);
private:
    EulerTrail() = delete;
    EulerTrail(const campion::graph::EulerTrail&) = delete;
    EulerTrail(campion::graph::EulerTrail&&) noexcept = delete;
    EulerTrail operator=(const campion::graph::EulerTrail&) = delete;
    EulerTrail operator=(campion::graph::EulerTrail&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_EulerTrail_D_HPP
