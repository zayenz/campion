#ifndef CAMPION_graph_Colouring_D_HPP
#define CAMPION_graph_Colouring_D_HPP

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
    struct Colouring;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * A proper colouring: each node's colour and the number of colours, with a clique
 * whose size is a lower bound on the number of colours any colouring needs.
 */
class Colouring {
public:

  /**
   * Per node, its colour, numbered from zero. Adjacent nodes have different
   * colours.
   */
  inline campion::diplomat::span<const uint32_t> colours() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The number of colours, every one below it used, or zero for a graph with no
   * nodes.
   */
  inline uint32_t colour_count() const;

  /**
   * A clique of the graph. When `colour_count` equals its size, the colouring is
   * optimal.
   */
  inline campion::diplomat::span<const uint32_t> clique() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::graph::capi::Colouring* AsFFI() const;
    inline campion::graph::capi::Colouring* AsFFI();
    inline static const campion::graph::Colouring* FromFFI(const campion::graph::capi::Colouring* ptr);
    inline static campion::graph::Colouring* FromFFI(campion::graph::capi::Colouring* ptr);
    inline static void operator delete(void* ptr);
private:
    Colouring() = delete;
    Colouring(const campion::graph::Colouring&) = delete;
    Colouring(campion::graph::Colouring&&) noexcept = delete;
    Colouring operator=(const campion::graph::Colouring&) = delete;
    Colouring operator=(campion::graph::Colouring&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Colouring_D_HPP
