#ifndef CAMPION_graph_SccWorkspace_D_HPP
#define CAMPION_graph_SccWorkspace_D_HPP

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
namespace capi { struct Digraph; }
class Digraph;
namespace capi { struct SccWorkspace; }
class SccWorkspace;
class SccError;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct SccWorkspace;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * The buffers of Tarjan's strongly connected components and the last result,
 * reused between solves. Once it has solved a digraph, a solve of a digraph with
 * no more nodes allocates nothing, whatever its shape. Before the first solve
 * every result is empty or zero.
 */
class SccWorkspace {
public:

  inline static std::unique_ptr<campion::graph::SccWorkspace> create();

  /**
   * Finds the strongly connected components of `graph` with Tarjan's
   * algorithm, and a cycle if it has one.
   */
  inline campion::diplomat::result<std::monostate, campion::graph::SccError> solve(const campion::graph::Digraph& graph);

  /**
   * The number of components.
   */
  inline uint32_t count() const;

  /**
   * Per node, its component. Components are numbered from zero so that no
   * edge runs from a higher number to a lower one.
   */
  inline campion::diplomat::span<const uint32_t> labels() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The nodes in order of their component's number.
   */
  inline campion::diplomat::span<const uint32_t> grouped_nodes() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The forward arcs of a cycle with no repeated node and at least two edges,
   * in order, or nothing if the only cycles are self-loops. Arc `2e` runs along
   * edge `e` from its first end to its second.
   */
  inline campion::diplomat::span<const uint32_t> cycle() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The nodes in an order that runs every edge but a self-loop forward, which
   * is `grouped_nodes`, or nothing if `cycle` is not empty.
   */
  inline campion::diplomat::span<const uint32_t> topological_order() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::graph::capi::SccWorkspace* AsFFI() const;
    inline campion::graph::capi::SccWorkspace* AsFFI();
    inline static const campion::graph::SccWorkspace* FromFFI(const campion::graph::capi::SccWorkspace* ptr);
    inline static campion::graph::SccWorkspace* FromFFI(campion::graph::capi::SccWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    SccWorkspace() = delete;
    SccWorkspace(const campion::graph::SccWorkspace&) = delete;
    SccWorkspace(campion::graph::SccWorkspace&&) noexcept = delete;
    SccWorkspace operator=(const campion::graph::SccWorkspace&) = delete;
    SccWorkspace operator=(campion::graph::SccWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_SccWorkspace_D_HPP
