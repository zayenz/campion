#ifndef CAMPION_graph_EdgeColouring_D_HPP
#define CAMPION_graph_EdgeColouring_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::graph {
namespace capi {
    struct EdgeColouring;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * A proper edge colouring, with a lower bound on the number of colours any edge
 * colouring needs.
 */
class EdgeColouring {
public:

  /**
   * Per edge, its colour, numbered from zero, or -1 for a self-loop. Edges that
   * share a node have different colours.
   */
  inline campion::diplomat::span<const int64_t> colours() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The number of colours, every one below it used.
   */
  inline uint32_t colour_count() const;

  /**
   * The most edges other than self-loops at one node. When `colour_count` equals
   * it, the colouring is optimal. When `colour_count` is one more, the colouring
   * may or may not be.
   */
  inline uint32_t maximum_degree() const;

    inline const campion::graph::capi::EdgeColouring* AsFFI() const;
    inline campion::graph::capi::EdgeColouring* AsFFI();
    inline static const campion::graph::EdgeColouring* FromFFI(const campion::graph::capi::EdgeColouring* ptr);
    inline static campion::graph::EdgeColouring* FromFFI(campion::graph::capi::EdgeColouring* ptr);
    inline static void operator delete(void* ptr);
private:
    EdgeColouring() = delete;
    EdgeColouring(const campion::graph::EdgeColouring&) = delete;
    EdgeColouring(campion::graph::EdgeColouring&&) noexcept = delete;
    EdgeColouring operator=(const campion::graph::EdgeColouring&) = delete;
    EdgeColouring operator=(campion::graph::EdgeColouring&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_EdgeColouring_D_HPP
