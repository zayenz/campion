#ifndef CAMPION_graph_Int64WeightedMatchingWorkspace_D_HPP
#define CAMPION_graph_Int64WeightedMatchingWorkspace_D_HPP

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
namespace capi { struct Graph; }
class Graph;
namespace capi { struct Int64Duals; }
class Int64Duals;
namespace capi { struct Int64WeightedMatchingWorkspace; }
class Int64WeightedMatchingWorkspace;
class WeightError;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct Int64WeightedMatchingWorkspace;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * The buffers of the weighted blossom and its last result, reused
 * between solves. Once a solve of the same kind has warmed it up, a solve
 * allocates nothing for a graph with no more nodes and no more edges than
 * one it has solved. Before the first solve every result is empty or zero.
 *
 * An infinite weight makes its edge absent, and a self-loop is inert. On
 * `double` the solve rounds as Rust's does, so the matching is valid but
 * can fall short of the optimum, in weight or in size. It is optimal, and
 * its weight exact, when the weights are integers and kW, with k and W as
 * `WeightError::Overflow` defines them, is below 2^53.
 */
class Int64WeightedMatchingWorkspace {
public:

  inline static std::unique_ptr<campion::graph::Int64WeightedMatchingWorkspace> create();

  /**
   * Finds a matching of greatest weight, of any size. `weights` has one
   * weight per edge, indexed by edge id, and may be negative.
   */
  inline campion::diplomat::result<std::monostate, campion::graph::WeightError> maximum_weight_matching(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> weights);

  /**
   * Finds a heaviest matching among those with the most finite edges,
   * as `maximum_weight_matching` takes its weights.
   */
  inline campion::diplomat::result<std::monostate, campion::graph::WeightError> maximum_cardinality_matching(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> weights);

  /**
   * Per node, the arc id of its mate, or -1 if it is free, as
   * `MatchingWorkspace::mates` describes.
   */
  inline campion::diplomat::span<const int64_t> mates() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The matched edges, in ascending id order.
   */
  inline campion::diplomat::span<const uint32_t> edges() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The total weight of `edges`, summed in ascending id order.
   */
  inline int64_t weight() const;

  /**
   * The Gallai-Edmonds set of the finite edges, in ascending id order,
   * which proves that no matching of them is larger. It is empty after
   * `maximum_weight_matching`.
   */
  inline campion::diplomat::span<const uint32_t> barrier() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The duals of the last solve, which with the barrier prove the
   * matching optimal, on `double` only when the weights, the duals and
   * their sums are integers below 2^53. This allocates, and a solve does
   * not.
   */
  inline std::unique_ptr<campion::graph::Int64Duals> duals() const;

  /**
   * How many stages the last solve ran.
   */
  inline uint64_t stages() const;

  /**
   * How many blossoms the last solve closed.
   */
  inline uint64_t blossoms() const;

    inline const campion::graph::capi::Int64WeightedMatchingWorkspace* AsFFI() const;
    inline campion::graph::capi::Int64WeightedMatchingWorkspace* AsFFI();
    inline static const campion::graph::Int64WeightedMatchingWorkspace* FromFFI(const campion::graph::capi::Int64WeightedMatchingWorkspace* ptr);
    inline static campion::graph::Int64WeightedMatchingWorkspace* FromFFI(campion::graph::capi::Int64WeightedMatchingWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    Int64WeightedMatchingWorkspace() = delete;
    Int64WeightedMatchingWorkspace(const campion::graph::Int64WeightedMatchingWorkspace&) = delete;
    Int64WeightedMatchingWorkspace(campion::graph::Int64WeightedMatchingWorkspace&&) noexcept = delete;
    Int64WeightedMatchingWorkspace operator=(const campion::graph::Int64WeightedMatchingWorkspace&) = delete;
    Int64WeightedMatchingWorkspace operator=(campion::graph::Int64WeightedMatchingWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Int64WeightedMatchingWorkspace_D_HPP
