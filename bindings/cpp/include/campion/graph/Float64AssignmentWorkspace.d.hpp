#ifndef CAMPION_graph_Float64AssignmentWorkspace_D_HPP
#define CAMPION_graph_Float64AssignmentWorkspace_D_HPP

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
namespace capi { struct Float64AssignmentWorkspace; }
class Float64AssignmentWorkspace;
namespace capi { struct Graph; }
class Graph;
class AssignmentError;
class AssignmentStatus;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct Float64AssignmentWorkspace;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * The buffers of a minimum assignment of a bipartite `Graph` and its last
 * result, reused between calls, and the state that `reoptimise` starts
 * from. Once a solve has warmed it up, and a first `compute_forced_costs`
 * the buffers of its own, it allocates nothing for a graph whose sides are
 * no larger than those of one it has solved, when each re-solve names each
 * node at most once.
 *
 * Each call takes `is_right` and `costs` as `minimum_assignment` does.
 * After an optimal result `violator` is empty, and after an infeasible one
 * only `violator` has meaning. Before the first solve every result is empty
 * or zero. A refusal keeps the previous result, except after `Panic`.
 */
class Float64AssignmentWorkspace {
public:

  inline static std::unique_ptr<campion::graph::Float64AssignmentWorkspace> create();

  /**
   * Solves from scratch, as `minimum_assignment` does, and replaces the
   * previous result.
   */
  inline campion::diplomat::result<campion::graph::AssignmentStatus, campion::graph::AssignmentError> solve(const campion::graph::Graph& graph, campion::diplomat::span<const bool> is_right, campion::diplomat::span<const double> costs);

  /**
   * Solves again from the last result after some costs changed, with
   * `changed` naming every node with a cost that fell or became finite.
   * A rise needs no declaration, and neither does an edge forbidden with
   * an infinite cost. Either end of an edge may be named. With other
   * sides, this solves from scratch. If an undeclared cost fell, the
   * result can be suboptimal.
   */
  inline campion::diplomat::result<campion::graph::AssignmentStatus, campion::graph::AssignmentError> reoptimise(const campion::graph::Graph& graph, campion::diplomat::span<const bool> is_right, campion::diplomat::span<const double> costs, campion::diplomat::span<const uint32_t> changed);

  /**
   * Computes, per edge, the least cost of a complete assignment that
   * uses it, which `forced_costs` and `completable` then return. The
   * instance must be that of the last solve or re-solve. With other
   * sides, this solves it from scratch first.
   */
  inline campion::diplomat::result<std::monostate, campion::graph::AssignmentError> compute_forced_costs(const campion::graph::Graph& graph, campion::diplomat::span<const bool> is_right, campion::diplomat::span<const double> costs);

  /**
   * Per edge, its forced cost, where `completable` is true. Elsewhere no
   * complete assignment uses the edge, and the entry holds the cost
   * type's infinity, `INT64_MAX` or positive infinity. Empty
   * until `compute_forced_costs` runs after the last solve or re-solve.
   */
  inline campion::diplomat::span<const double> forced_costs() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Per edge, whether some complete assignment uses it, which is false
   * for a self-loop, an infinite edge and every edge after an infeasible
   * result. Empty when `forced_costs` is.
   */
  inline campion::diplomat::span<const bool> completable() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The chosen edges, in ascending id order.
   */
  inline campion::diplomat::span<const uint32_t> edges() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Per node, its potential, which proves the assignment of least cost,
   * on `double` only as `minimum_assignment` says.
   */
  inline campion::diplomat::span<const double> potentials() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The total cost of `edges`, summed in ascending id order.
   */
  inline double cost() const;

  /**
   * How many nodes the searches of the last solve or re-solve scanned.
   */
  inline uint64_t scans() const;

  /**
   * How many searches the last solve or re-solve ran. A re-solve runs
   * one per pair that it freed.
   */
  inline uint64_t searches() const;

  /**
   * Nodes of the smaller side, in ascending id order, with fewer
   * neighbours than members.
   */
  inline campion::diplomat::span<const uint32_t> violator() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::graph::capi::Float64AssignmentWorkspace* AsFFI() const;
    inline campion::graph::capi::Float64AssignmentWorkspace* AsFFI();
    inline static const campion::graph::Float64AssignmentWorkspace* FromFFI(const campion::graph::capi::Float64AssignmentWorkspace* ptr);
    inline static campion::graph::Float64AssignmentWorkspace* FromFFI(campion::graph::capi::Float64AssignmentWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64AssignmentWorkspace() = delete;
    Float64AssignmentWorkspace(const campion::graph::Float64AssignmentWorkspace&) = delete;
    Float64AssignmentWorkspace(campion::graph::Float64AssignmentWorkspace&&) noexcept = delete;
    Float64AssignmentWorkspace operator=(const campion::graph::Float64AssignmentWorkspace&) = delete;
    Float64AssignmentWorkspace operator=(campion::graph::Float64AssignmentWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Float64AssignmentWorkspace_D_HPP
