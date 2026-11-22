#ifndef CAMPION_graph_CoreDecomposition_D_HPP
#define CAMPION_graph_CoreDecomposition_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::graph {
namespace capi {
    struct CoreDecomposition;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * The core number of each node, a degeneracy order and the degeneracy.
 */
class CoreDecomposition {
public:

  /**
   * Per node, its core number.
   */
  inline campion::diplomat::span<const uint32_t> core_numbers() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Every node once, in the order the peeling removed them. Core numbers never
   * fall along it, and each node has at most `degeneracy` neighbours after it.
   */
  inline campion::diplomat::span<const uint32_t> order() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The largest core number, or zero for a graph with no nodes.
   */
  inline uint32_t degeneracy() const;

    inline const campion::graph::capi::CoreDecomposition* AsFFI() const;
    inline campion::graph::capi::CoreDecomposition* AsFFI();
    inline static const campion::graph::CoreDecomposition* FromFFI(const campion::graph::capi::CoreDecomposition* ptr);
    inline static campion::graph::CoreDecomposition* FromFFI(campion::graph::capi::CoreDecomposition* ptr);
    inline static void operator delete(void* ptr);
private:
    CoreDecomposition() = delete;
    CoreDecomposition(const campion::graph::CoreDecomposition&) = delete;
    CoreDecomposition(campion::graph::CoreDecomposition&&) noexcept = delete;
    CoreDecomposition operator=(const campion::graph::CoreDecomposition&) = delete;
    CoreDecomposition operator=(campion::graph::CoreDecomposition&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_CoreDecomposition_D_HPP
