#ifndef CAMPION_graph_Float64ArborescenceOutcome_D_HPP
#define CAMPION_graph_Float64ArborescenceOutcome_D_HPP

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
class ArborescenceStatus;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct Float64ArborescenceOutcome;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * The outcome of a minimum arborescence. After an optimal solve,
 * `unreachable` is empty. After an infeasible one, only `unreachable` has
 * meaning.
 *
 * The duals give set `i` the value `dual_values()[i]` and the parent
 * `dual_parents()[i]`, or -1 for none. Set `i` is node `i` alone for `i`
 * below the node count, and a contracted set after that, which holds the
 * sets that name it as their parent and comes after them.
 *
 * On `double` the search rounds as Rust's does, so the arborescence can be
 * slightly heavier than the lightest. It is minimum, its weight exact and
 * its duals a proof, when the weights are integers and 4nW, with n and W
 * as `ArborescenceError::Overflow` defines them, is below 2^53. The status
 * and `unreachable` are exact on `double` too.
 */
class Float64ArborescenceOutcome {
public:

  inline campion::graph::ArborescenceStatus status() const;

  /**
   * The chosen edges, in ascending id order.
   */
  inline campion::diplomat::span<const uint32_t> edges() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The total weight of `edges`, summed in ascending id order.
   */
  inline double weight() const;

  /**
   * Per set of the duals, the position of the contracted set that holds
   * it, or -1 for none.
   */
  inline campion::diplomat::span<const int64_t> dual_parents() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Per set of the duals, its value: zero on the root, of any sign on
   * another single node, and never negative on a contracted set.
   */
  inline campion::diplomat::span<const double> dual_values() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Every node that the root cannot reach along usable arcs, in
   * ascending id order.
   */
  inline campion::diplomat::span<const uint32_t> unreachable() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::graph::capi::Float64ArborescenceOutcome* AsFFI() const;
    inline campion::graph::capi::Float64ArborescenceOutcome* AsFFI();
    inline static const campion::graph::Float64ArborescenceOutcome* FromFFI(const campion::graph::capi::Float64ArborescenceOutcome* ptr);
    inline static campion::graph::Float64ArborescenceOutcome* FromFFI(campion::graph::capi::Float64ArborescenceOutcome* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64ArborescenceOutcome() = delete;
    Float64ArborescenceOutcome(const campion::graph::Float64ArborescenceOutcome&) = delete;
    Float64ArborescenceOutcome(campion::graph::Float64ArborescenceOutcome&&) noexcept = delete;
    Float64ArborescenceOutcome operator=(const campion::graph::Float64ArborescenceOutcome&) = delete;
    Float64ArborescenceOutcome operator=(campion::graph::Float64ArborescenceOutcome&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Float64ArborescenceOutcome_D_HPP
