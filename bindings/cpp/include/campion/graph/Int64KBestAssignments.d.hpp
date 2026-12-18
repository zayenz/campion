#ifndef CAMPION_graph_Int64KBestAssignments_D_HPP
#define CAMPION_graph_Int64KBestAssignments_D_HPP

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
    struct Int64KBestAssignments;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * The cheapest assignments of a k-best search, in non-decreasing order of
 * cost. Assignment `i` costs `costs()[i]` and has the edges
 * `edges()[offsets()[i]]` up to, but not including,
 * `edges()[offsets()[i + 1]]`, in ascending id order. After an infeasible
 * search, only `violator` has meaning.
 *
 * On `double` the costs can round, so the list can be out of order or miss
 * an assignment.
 */
class Int64KBestAssignments {
public:

  inline campion::graph::AssignmentStatus status() const;

  /**
   * Per assignment, the total cost of its edges, summed in ascending id
   * order.
   */
  inline campion::diplomat::span<const int64_t> costs() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const uint32_t> edges() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * One offset per assignment and one more, starting with 0.
   */
  inline campion::diplomat::span<const size_t> offsets() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Nodes of the smaller side, in ascending id order, with fewer
   * neighbours than members.
   */
  inline campion::diplomat::span<const uint32_t> violator() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::graph::capi::Int64KBestAssignments* AsFFI() const;
    inline campion::graph::capi::Int64KBestAssignments* AsFFI();
    inline static const campion::graph::Int64KBestAssignments* FromFFI(const campion::graph::capi::Int64KBestAssignments* ptr);
    inline static campion::graph::Int64KBestAssignments* FromFFI(campion::graph::capi::Int64KBestAssignments* ptr);
    inline static void operator delete(void* ptr);
private:
    Int64KBestAssignments() = delete;
    Int64KBestAssignments(const campion::graph::Int64KBestAssignments&) = delete;
    Int64KBestAssignments(campion::graph::Int64KBestAssignments&&) noexcept = delete;
    Int64KBestAssignments operator=(const campion::graph::Int64KBestAssignments&) = delete;
    Int64KBestAssignments operator=(campion::graph::Int64KBestAssignments&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Int64KBestAssignments_D_HPP
