#ifndef CAMPION_graph_GeneralMatchingWorkspace_D_HPP
#define CAMPION_graph_GeneralMatchingWorkspace_D_HPP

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
namespace capi { struct GeneralMatchingWorkspace; }
class GeneralMatchingWorkspace;
namespace capi { struct Graph; }
class Graph;
class MatchingError;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct GeneralMatchingWorkspace;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * The buffers of Edmonds' algorithm and its last result, reused between solves.
 * Once warmed up, it allocates nothing for a graph with no more nodes and no
 * more edges than one it has solved. Before the first solve every result is
 * empty or zero.
 */
class GeneralMatchingWorkspace {
public:

  inline static std::unique_ptr<campion::graph::GeneralMatchingWorkspace> create();

  /**
   * Finds a maximum matching of `graph`, which may be any graph, with
   * Edmonds' algorithm.
   */
  inline campion::diplomat::result<std::monostate, campion::graph::MatchingError> maximum_matching(const campion::graph::Graph& graph);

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
   * The Gallai-Edmonds set A, in ascending id order: the nodes outside the set
   * D of nodes that some maximum matching leaves free, with a neighbour in D.
   * It proves the matching maximum, and it depends only on the graph.
   */
  inline campion::diplomat::span<const uint32_t> barrier() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * How many alternating trees the last solve grew.
   */
  inline uint64_t searches() const;

  /**
   * How many blossoms the last solve closed.
   */
  inline uint64_t blossoms() const;

    inline const campion::graph::capi::GeneralMatchingWorkspace* AsFFI() const;
    inline campion::graph::capi::GeneralMatchingWorkspace* AsFFI();
    inline static const campion::graph::GeneralMatchingWorkspace* FromFFI(const campion::graph::capi::GeneralMatchingWorkspace* ptr);
    inline static campion::graph::GeneralMatchingWorkspace* FromFFI(campion::graph::capi::GeneralMatchingWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    GeneralMatchingWorkspace() = delete;
    GeneralMatchingWorkspace(const campion::graph::GeneralMatchingWorkspace&) = delete;
    GeneralMatchingWorkspace(campion::graph::GeneralMatchingWorkspace&&) noexcept = delete;
    GeneralMatchingWorkspace operator=(const campion::graph::GeneralMatchingWorkspace&) = delete;
    GeneralMatchingWorkspace operator=(campion::graph::GeneralMatchingWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_GeneralMatchingWorkspace_D_HPP
