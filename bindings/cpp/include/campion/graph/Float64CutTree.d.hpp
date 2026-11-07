#ifndef CAMPION_graph_Float64CutTree_D_HPP
#define CAMPION_graph_Float64CutTree_D_HPP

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
    struct Float64CutTree;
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
class Float64CutTree {
public:

  inline campion::diplomat::span<const uint32_t> children() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const uint32_t> parents() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The value of a minimum cut between the ends of each tree edge, up
   * to rounding on `double`.
   */
  inline campion::diplomat::span<const double> values() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The sum of `values`, in that order.
   */
  inline double total() const;

  /**
   * The value of a minimum cut between `first` and `second`, up to
   * rounding on `double`, or none if they are one node or the tree
   * does not hold them both.
   */
  inline std::optional<double> minimum_cut(uint32_t first, uint32_t second) const;

  /**
   * The subtree of `child`, which is a minimum cut between it and its
   * parent, up to rounding on `double`, or none if no tree edge has
   * that child.
   */
  inline campion::diplomat::maybe_null<std::unique_ptr<campion::graph::Subtree>> side(uint32_t child) const;

    inline const campion::graph::capi::Float64CutTree* AsFFI() const;
    inline campion::graph::capi::Float64CutTree* AsFFI();
    inline static const campion::graph::Float64CutTree* FromFFI(const campion::graph::capi::Float64CutTree* ptr);
    inline static campion::graph::Float64CutTree* FromFFI(campion::graph::capi::Float64CutTree* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64CutTree() = delete;
    Float64CutTree(const campion::graph::Float64CutTree&) = delete;
    Float64CutTree(campion::graph::Float64CutTree&&) noexcept = delete;
    Float64CutTree operator=(const campion::graph::Float64CutTree&) = delete;
    Float64CutTree operator=(campion::graph::Float64CutTree&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Float64CutTree_D_HPP
