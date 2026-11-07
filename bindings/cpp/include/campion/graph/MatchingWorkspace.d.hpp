#ifndef CAMPION_graph_MatchingWorkspace_D_HPP
#define CAMPION_graph_MatchingWorkspace_D_HPP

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
namespace capi { struct MatchingWorkspace; }
class MatchingWorkspace;
class SidesError;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct MatchingWorkspace;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * The buffers of Hopcroft-Karp and its last result, reused between solves. Once
 * warmed up, it allocates nothing for a graph with no more nodes and no more
 * edges than one it has solved. Before the first solve every result is empty or
 * zero.
 */
class MatchingWorkspace {
public:

  inline static std::unique_ptr<campion::graph::MatchingWorkspace> create();

  /**
   * Finds a maximum matching of the bipartite `graph` with Hopcroft-Karp.
   * `is_right` has one flag per node, true for the right side.
   */
  inline campion::diplomat::result<std::monostate, campion::graph::SidesError> maximum_bipartite_matching(const campion::graph::Graph& graph, campion::diplomat::span<const bool> is_right);

  /**
   * Per node, the arc id of its mate, or -1 if it is free. Arc `2e` runs
   * along edge `e` from its first end to its second, and arc `2e + 1` runs
   * back.
   */
  inline campion::diplomat::span<const int64_t> mates() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The matched edges, in ascending id order.
   */
  inline campion::diplomat::span<const uint32_t> edges() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * A König cover, in ascending id order: as many nodes as `edges`, with an end
   * of every edge other than a self-loop among them, which proves the matching
   * maximum.
   */
  inline campion::diplomat::span<const uint32_t> cover() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * How many search phases the last solve ran.
   */
  inline uint32_t phases() const;

  /**
   * How many augmenting path searches the last solve ran.
   */
  inline uint64_t searches() const;

    inline const campion::graph::capi::MatchingWorkspace* AsFFI() const;
    inline campion::graph::capi::MatchingWorkspace* AsFFI();
    inline static const campion::graph::MatchingWorkspace* FromFFI(const campion::graph::capi::MatchingWorkspace* ptr);
    inline static campion::graph::MatchingWorkspace* FromFFI(campion::graph::capi::MatchingWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    MatchingWorkspace() = delete;
    MatchingWorkspace(const campion::graph::MatchingWorkspace&) = delete;
    MatchingWorkspace(campion::graph::MatchingWorkspace&&) noexcept = delete;
    MatchingWorkspace operator=(const campion::graph::MatchingWorkspace&) = delete;
    MatchingWorkspace operator=(campion::graph::MatchingWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_MatchingWorkspace_D_HPP
