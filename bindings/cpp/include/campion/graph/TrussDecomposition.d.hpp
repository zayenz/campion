#ifndef CAMPION_graph_TrussDecomposition_D_HPP
#define CAMPION_graph_TrussDecomposition_D_HPP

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
    struct TrussDecomposition;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Each edge's truss number, the peeling order of the distinct pairs of adjacent
 * nodes, and the largest truss number.
 */
class TrussDecomposition {
public:

  /**
   * Per edge, the largest k of a k-truss that holds it, shared by parallel edges,
   * or -1 for a self-loop, which no truss holds.
   */
  inline campion::diplomat::span<const int64_t> truss_numbers() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The distinct pairs in the order the peeling removed them, two nodes per pair,
   * lower node first: pair `i` is `order()[2 * i]` and `order()[2 * i + 1]`.
   */
  inline campion::diplomat::span<const uint32_t> order() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The largest truss number, or zero for a graph with no edge between two nodes.
   */
  inline uint32_t max_truss() const;

    inline const campion::graph::capi::TrussDecomposition* AsFFI() const;
    inline campion::graph::capi::TrussDecomposition* AsFFI();
    inline static const campion::graph::TrussDecomposition* FromFFI(const campion::graph::capi::TrussDecomposition* ptr);
    inline static campion::graph::TrussDecomposition* FromFFI(campion::graph::capi::TrussDecomposition* ptr);
    inline static void operator delete(void* ptr);
private:
    TrussDecomposition() = delete;
    TrussDecomposition(const campion::graph::TrussDecomposition&) = delete;
    TrussDecomposition(campion::graph::TrussDecomposition&&) noexcept = delete;
    TrussDecomposition operator=(const campion::graph::TrussDecomposition&) = delete;
    TrussDecomposition operator=(campion::graph::TrussDecomposition&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_TrussDecomposition_D_HPP
