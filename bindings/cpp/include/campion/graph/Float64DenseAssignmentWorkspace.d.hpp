#ifndef CAMPION_graph_Float64DenseAssignmentWorkspace_D_HPP
#define CAMPION_graph_Float64DenseAssignmentWorkspace_D_HPP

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
namespace capi { struct Float64DenseAssignmentWorkspace; }
class Float64DenseAssignmentWorkspace;
class AssignmentError;
class AssignmentStatus;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct Float64DenseAssignmentWorkspace;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * The buffers of a minimum assignment of a cost matrix and its last result,
 * reused between calls, and the state that `reoptimise` starts from. Once
 * a solve has warmed it up, and a first `compute_forced_costs` the buffers
 * of its own, it allocates nothing for a matrix with no more rows and no
 * more columns than one it has solved, when each re-solve names each row
 * and column at most once.
 *
 * Each call takes `rows * columns` costs in row-major order. Matrix row `r`
 * is node `r` and matrix column `c` is node `rows + c`, which `changed`
 * and `violator` use. An infinite cost forbids its pair. After an optimal
 * result `violator` is empty, and after an infeasible one only `violator`
 * has meaning. Before the first solve every result is empty or zero. A
 * refusal keeps the previous result, except after `Panic`.
 */
class Float64DenseAssignmentWorkspace {
public:

  inline static std::unique_ptr<campion::graph::Float64DenseAssignmentWorkspace> create();

  /**
   * Finds an assignment of least cost that covers every row or every
   * column, whichever are fewer, and replaces the previous result.
   */
  inline campion::diplomat::result<campion::graph::AssignmentStatus, campion::graph::AssignmentError> solve(uint32_t rows, uint32_t columns, campion::diplomat::span<const double> costs);

  /**
   * Solves again from the last result after some costs changed, with
   * `changed` naming every row and column with a cost that fell or
   * became finite. A rise needs no declaration, and neither does a pair
   * forbidden with an infinite cost. With another shape, this solves
   * from scratch. If an undeclared cost fell, the result can be
   * suboptimal.
   */
  inline campion::diplomat::result<campion::graph::AssignmentStatus, campion::graph::AssignmentError> reoptimise(uint32_t rows, uint32_t columns, campion::diplomat::span<const double> costs, campion::diplomat::span<const uint32_t> changed);

  /**
   * Computes, per pair, the least cost of a complete assignment that
   * uses it, which `forced_costs` and `completable` then return. The
   * instance must be that of the last solve or re-solve. With another
   * shape, this solves it from scratch first.
   */
  inline campion::diplomat::result<std::monostate, campion::graph::AssignmentError> compute_forced_costs(uint32_t rows, uint32_t columns, campion::diplomat::span<const double> costs);

  /**
   * Per pair in row-major order, its forced cost, where `completable` is
   * true. Elsewhere no complete assignment uses the pair, and the entry
   * holds the cost type's infinity, `INT64_MAX` or positive infinity.
   * Empty until `compute_forced_costs` runs after the last
   * solve or re-solve.
   */
  inline campion::diplomat::span<const double> forced_costs() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Per pair in row-major order, whether some complete assignment uses
   * it, which is false for a forbidden pair and every pair after an
   * infeasible result. Empty when `forced_costs` is.
   */
  inline campion::diplomat::span<const bool> completable() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Per row, its column, or -1 if it is free, which happens only when
   * there are more rows than columns.
   */
  inline campion::diplomat::span<const int64_t> columns() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Per row, its potential. With `column_potentials`, this proves the
   * assignment of least cost, on `double` only as `minimum_assignment`
   * says.
   */
  inline campion::diplomat::span<const double> row_potentials() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Per column, its potential.
   */
  inline campion::diplomat::span<const double> column_potentials() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The total cost, summed in ascending row order.
   */
  inline double cost() const;

  /**
   * How many rows or columns the searches of the last solve or re-solve
   * scanned.
   */
  inline uint64_t scans() const;

  /**
   * How many searches the last solve or re-solve ran. A re-solve runs
   * one per pair that it freed.
   */
  inline uint64_t searches() const;

  /**
   * Rows or columns of the smaller side, as node ids in ascending order,
   * with fewer neighbours than members.
   */
  inline campion::diplomat::span<const uint32_t> violator() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::graph::capi::Float64DenseAssignmentWorkspace* AsFFI() const;
    inline campion::graph::capi::Float64DenseAssignmentWorkspace* AsFFI();
    inline static const campion::graph::Float64DenseAssignmentWorkspace* FromFFI(const campion::graph::capi::Float64DenseAssignmentWorkspace* ptr);
    inline static campion::graph::Float64DenseAssignmentWorkspace* FromFFI(campion::graph::capi::Float64DenseAssignmentWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64DenseAssignmentWorkspace() = delete;
    Float64DenseAssignmentWorkspace(const campion::graph::Float64DenseAssignmentWorkspace&) = delete;
    Float64DenseAssignmentWorkspace(campion::graph::Float64DenseAssignmentWorkspace&&) noexcept = delete;
    Float64DenseAssignmentWorkspace operator=(const campion::graph::Float64DenseAssignmentWorkspace&) = delete;
    Float64DenseAssignmentWorkspace operator=(campion::graph::Float64DenseAssignmentWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Float64DenseAssignmentWorkspace_D_HPP
