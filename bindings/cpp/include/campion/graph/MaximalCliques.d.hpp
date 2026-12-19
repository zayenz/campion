#ifndef CAMPION_graph_MaximalCliques_D_HPP
#define CAMPION_graph_MaximalCliques_D_HPP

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
    struct MaximalCliques;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Maximal cliques, each with its nodes in ascending order. Clique `i` is
 * `nodes()[offsets()[i]]` up to, but not including, `nodes()[offsets()[i + 1]]`.
 */
class MaximalCliques {
public:

  /**
   * The number of cliques.
   */
  inline size_t count() const;

  inline campion::diplomat::span<const uint32_t> nodes() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * One offset per clique and one more, starting with 0.
   */
  inline campion::diplomat::span<const size_t> offsets() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::graph::capi::MaximalCliques* AsFFI() const;
    inline campion::graph::capi::MaximalCliques* AsFFI();
    inline static const campion::graph::MaximalCliques* FromFFI(const campion::graph::capi::MaximalCliques* ptr);
    inline static campion::graph::MaximalCliques* FromFFI(campion::graph::capi::MaximalCliques* ptr);
    inline static void operator delete(void* ptr);
private:
    MaximalCliques() = delete;
    MaximalCliques(const campion::graph::MaximalCliques&) = delete;
    MaximalCliques(campion::graph::MaximalCliques&&) noexcept = delete;
    MaximalCliques operator=(const campion::graph::MaximalCliques&) = delete;
    MaximalCliques operator=(campion::graph::MaximalCliques&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_MaximalCliques_D_HPP
