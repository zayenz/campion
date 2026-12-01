#ifndef CAMPION_graph_Float64AssignmentOutcome_D_HPP
#define CAMPION_graph_Float64AssignmentOutcome_D_HPP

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
class AssignmentStatus;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct Float64AssignmentOutcome;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * The outcome of a minimum assignment. After an optimal solve, `violator`
 * is empty. After an infeasible one, only `violator` has meaning.
 *
 * On `double` the search rounds as Rust's does, so the assignment is
 * complete but may not be of least cost. It is, and its cost is exact,
 * when the costs are integers and kM, with k and M as
 * `AssignmentError::Overflow` defines them, is below 2^53.
 */
class Float64AssignmentOutcome {
public:

  inline campion::graph::AssignmentStatus status() const;

  /**
   * The chosen edges, in ascending id order.
   */
  inline campion::diplomat::span<const uint32_t> edges() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Per node, its potential, which proves the assignment of least cost,
   * on `double` only as the outcome says.
   */
  inline campion::diplomat::span<const double> potentials() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The total cost of `edges`, summed in ascending id order.
   */
  inline double cost() const;

  /**
   * How many nodes the searches after the initialisation scanned.
   */
  inline uint64_t scans() const;

  /**
   * Nodes of the smaller side, in ascending id order, with fewer
   * neighbours than members.
   */
  inline campion::diplomat::span<const uint32_t> violator() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::graph::capi::Float64AssignmentOutcome* AsFFI() const;
    inline campion::graph::capi::Float64AssignmentOutcome* AsFFI();
    inline static const campion::graph::Float64AssignmentOutcome* FromFFI(const campion::graph::capi::Float64AssignmentOutcome* ptr);
    inline static campion::graph::Float64AssignmentOutcome* FromFFI(campion::graph::capi::Float64AssignmentOutcome* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64AssignmentOutcome() = delete;
    Float64AssignmentOutcome(const campion::graph::Float64AssignmentOutcome&) = delete;
    Float64AssignmentOutcome(campion::graph::Float64AssignmentOutcome&&) noexcept = delete;
    Float64AssignmentOutcome operator=(const campion::graph::Float64AssignmentOutcome&) = delete;
    Float64AssignmentOutcome operator=(campion::graph::Float64AssignmentOutcome&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Float64AssignmentOutcome_D_HPP
