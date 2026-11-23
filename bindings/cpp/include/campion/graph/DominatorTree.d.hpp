#ifndef CAMPION_graph_DominatorTree_D_HPP
#define CAMPION_graph_DominatorTree_D_HPP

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
    struct DominatorTree;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Each node's immediate dominator, a low-high order of the nodes the root reaches,
 * and the sum of their depths in the tree.
 */
class DominatorTree {
public:

  /**
   * Per node, its immediate dominator, or -1 for the root and for each node the
   * root cannot reach.
   */
  inline campion::diplomat::span<const int64_t> immediate_dominators() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The nodes the root reaches, root first, in a low-high order of the tree,
   * which certifies it.
   */
  inline campion::diplomat::span<const uint32_t> low_high_order() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The sum over the reachable nodes of their depth in the tree, where the root
   * has depth zero.
   */
  inline uint64_t depth_sum() const;

    inline const campion::graph::capi::DominatorTree* AsFFI() const;
    inline campion::graph::capi::DominatorTree* AsFFI();
    inline static const campion::graph::DominatorTree* FromFFI(const campion::graph::capi::DominatorTree* ptr);
    inline static campion::graph::DominatorTree* FromFFI(campion::graph::capi::DominatorTree* ptr);
    inline static void operator delete(void* ptr);
private:
    DominatorTree() = delete;
    DominatorTree(const campion::graph::DominatorTree&) = delete;
    DominatorTree(campion::graph::DominatorTree&&) noexcept = delete;
    DominatorTree operator=(const campion::graph::DominatorTree&) = delete;
    DominatorTree operator=(campion::graph::DominatorTree&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_DominatorTree_D_HPP
