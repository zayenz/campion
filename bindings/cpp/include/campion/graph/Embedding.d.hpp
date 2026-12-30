#ifndef CAMPION_graph_Embedding_D_HPP
#define CAMPION_graph_Embedding_D_HPP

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
    struct Embedding;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * A drawing in the plane without crossings, given by the order in which the edges
 * leave each node.
 */
class Embedding {
public:

  /**
   * Every arc once: those leaving node 0 in clockwise order, then those leaving
   * node 1, and so on. Arc `2 * e` runs along edge `e` from its source to its
   * target, and arc `2 * e + 1` back.
   */
  inline campion::diplomat::span<const uint32_t> rotation() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The number of faces, the outer face included.
   */
  inline uint32_t face_count() const;

    inline const campion::graph::capi::Embedding* AsFFI() const;
    inline campion::graph::capi::Embedding* AsFFI();
    inline static const campion::graph::Embedding* FromFFI(const campion::graph::capi::Embedding* ptr);
    inline static campion::graph::Embedding* FromFFI(campion::graph::capi::Embedding* ptr);
    inline static void operator delete(void* ptr);
private:
    Embedding() = delete;
    Embedding(const campion::graph::Embedding&) = delete;
    Embedding(campion::graph::Embedding&&) noexcept = delete;
    Embedding operator=(const campion::graph::Embedding&) = delete;
    Embedding operator=(campion::graph::Embedding&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Embedding_D_HPP
