#ifndef CAMPION_graph_TreeDecomposition_D_HPP
#define CAMPION_graph_TreeDecomposition_D_HPP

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
    struct TreeDecomposition;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * A tree decomposition from an elimination order. Bag `i` holds `order()[i]` and
 * its later neighbours in the fill graph, in ascending order, which are
 * `bag_nodes()[bag_offsets()[i]]` up to, but not including,
 * `bag_nodes()[bag_offsets()[i + 1]]`. Tree edge `j` joins bags
 * `edge_sources()[j]` and `edge_targets()[j]`.
 */
class TreeDecomposition {
public:

  /**
   * Every node once, in the order of elimination.
   */
  inline campion::diplomat::span<const uint32_t> order() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const uint32_t> bag_nodes() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * One offset per bag and one more, starting with 0.
   */
  inline campion::diplomat::span<const size_t> bag_offsets() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const uint32_t> edge_sources() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const uint32_t> edge_targets() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The size of the largest bag minus one, or zero if there are no bags.
   */
  inline uint32_t width() const;

    inline const campion::graph::capi::TreeDecomposition* AsFFI() const;
    inline campion::graph::capi::TreeDecomposition* AsFFI();
    inline static const campion::graph::TreeDecomposition* FromFFI(const campion::graph::capi::TreeDecomposition* ptr);
    inline static campion::graph::TreeDecomposition* FromFFI(campion::graph::capi::TreeDecomposition* ptr);
    inline static void operator delete(void* ptr);
private:
    TreeDecomposition() = delete;
    TreeDecomposition(const campion::graph::TreeDecomposition&) = delete;
    TreeDecomposition(campion::graph::TreeDecomposition&&) noexcept = delete;
    TreeDecomposition operator=(const campion::graph::TreeDecomposition&) = delete;
    TreeDecomposition operator=(campion::graph::TreeDecomposition&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_TreeDecomposition_D_HPP
