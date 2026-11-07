#ifndef CAMPION_graph_Condensation_D_HPP
#define CAMPION_graph_Condensation_D_HPP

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
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct Condensation;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * A digraph with each strongly connected component contracted to a node.
 */
class Condensation {
public:

  /**
   * The contracted digraph. Node `c` is component `c`, so each edge runs from
   * a lower id to a higher one. Every edge between two components stays, so it
   * can have parallel edges.
   */
  inline const campion::graph::Digraph& graph() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Per edge of `graph`, the input edge it stands for, in ascending order.
   */
  inline campion::diplomat::span<const uint32_t> input_edges() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Per input node, its component, as `SccWorkspace::labels` numbers them.
   */
  inline campion::diplomat::span<const uint32_t> labels() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::graph::capi::Condensation* AsFFI() const;
    inline campion::graph::capi::Condensation* AsFFI();
    inline static const campion::graph::Condensation* FromFFI(const campion::graph::capi::Condensation* ptr);
    inline static campion::graph::Condensation* FromFFI(campion::graph::capi::Condensation* ptr);
    inline static void operator delete(void* ptr);
private:
    Condensation() = delete;
    Condensation(const campion::graph::Condensation&) = delete;
    Condensation(campion::graph::Condensation&&) noexcept = delete;
    Condensation operator=(const campion::graph::Condensation&) = delete;
    Condensation operator=(campion::graph::Condensation&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Condensation_D_HPP
