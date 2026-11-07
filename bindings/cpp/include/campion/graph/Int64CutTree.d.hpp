#ifndef CAMPION_graph_Int64CutTree_D_HPP
#define CAMPION_graph_Int64CutTree_D_HPP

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
namespace capi { struct Subtree; }
class Subtree;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct Int64CutTree;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * A cut tree rooted at node 0. Entry `i` of `children`, `parents` and
 * `values` is the tree edge above node `i + 1`.
 *
 * On `double` its cuts are minimum only up to rounding. They are true
 * minima, and its values and total exact, when the weights are
 * integers and 2T, with T as `CutTreeError::Overflow` defines it, is
 * below 2^53.
 */
class Int64CutTree {
public:

  inline campion::diplomat::span<const uint32_t> children() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const uint32_t> parents() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The value of a minimum cut between the ends of each tree edge, up
   * to rounding on `double`.
   */
  inline campion::diplomat::span<const int64_t> values() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The sum of `values`, in that order.
   */
  inline int64_t total() const;

  /**
   * The value of a minimum cut between `first` and `second`, up to
   * rounding on `double`, or none if they are one node or the tree
   * does not hold them both.
   */
  inline std::optional<int64_t> minimum_cut(uint32_t first, uint32_t second) const;

  /**
   * The subtree of `child`, which is a minimum cut between it and its
   * parent, up to rounding on `double`, or none if no tree edge has
   * that child.
   */
  inline campion::diplomat::maybe_null<std::unique_ptr<campion::graph::Subtree>> side(uint32_t child) const;

    inline const campion::graph::capi::Int64CutTree* AsFFI() const;
    inline campion::graph::capi::Int64CutTree* AsFFI();
    inline static const campion::graph::Int64CutTree* FromFFI(const campion::graph::capi::Int64CutTree* ptr);
    inline static campion::graph::Int64CutTree* FromFFI(campion::graph::capi::Int64CutTree* ptr);
    inline static void operator delete(void* ptr);
private:
    Int64CutTree() = delete;
    Int64CutTree(const campion::graph::Int64CutTree&) = delete;
    Int64CutTree(campion::graph::Int64CutTree&&) noexcept = delete;
    Int64CutTree operator=(const campion::graph::Int64CutTree&) = delete;
    Int64CutTree operator=(campion::graph::Int64CutTree&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Int64CutTree_D_HPP
