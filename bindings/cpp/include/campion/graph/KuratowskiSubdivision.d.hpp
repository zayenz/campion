#ifndef CAMPION_graph_KuratowskiSubdivision_D_HPP
#define CAMPION_graph_KuratowskiSubdivision_D_HPP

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
class KuratowskiGraph;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct KuratowskiSubdivision;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * A part of a graph that is a subdivision of K5 or K3,3, and so proves the graph not
 * planar.
 */
class KuratowskiSubdivision {
public:

  /**
   * Which of the two graphs the edges subdivide.
   */
  inline campion::graph::KuratowskiGraph graph() const;

  /**
   * The edges of the subdivision, in ascending order.
   */
  inline campion::diplomat::span<const uint32_t> edges() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::graph::capi::KuratowskiSubdivision* AsFFI() const;
    inline campion::graph::capi::KuratowskiSubdivision* AsFFI();
    inline static const campion::graph::KuratowskiSubdivision* FromFFI(const campion::graph::capi::KuratowskiSubdivision* ptr);
    inline static campion::graph::KuratowskiSubdivision* FromFFI(campion::graph::capi::KuratowskiSubdivision* ptr);
    inline static void operator delete(void* ptr);
private:
    KuratowskiSubdivision() = delete;
    KuratowskiSubdivision(const campion::graph::KuratowskiSubdivision&) = delete;
    KuratowskiSubdivision(campion::graph::KuratowskiSubdivision&&) noexcept = delete;
    KuratowskiSubdivision operator=(const campion::graph::KuratowskiSubdivision&) = delete;
    KuratowskiSubdivision operator=(campion::graph::KuratowskiSubdivision&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_KuratowskiSubdivision_D_HPP
