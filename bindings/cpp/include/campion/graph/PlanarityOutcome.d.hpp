#ifndef CAMPION_graph_PlanarityOutcome_D_HPP
#define CAMPION_graph_PlanarityOutcome_D_HPP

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
namespace capi { struct Embedding; }
class Embedding;
namespace capi { struct KuratowskiSubdivision; }
class KuratowskiSubdivision;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct PlanarityOutcome;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * The verdict of a planarity test with its proof: an embedding of a planar graph, or
 * a Kuratowski subdivision in any other.
 */
class PlanarityOutcome {
public:

  /**
   * Whether the graph is planar, and so whether it has an `embedding` rather than a
   * `subdivision`.
   */
  inline bool is_planar() const;

  /**
   * The embedding, or none if the graph is not planar.
   */
  inline campion::diplomat::maybe_null<const campion::graph::Embedding*> embedding() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The subdivision, or none if the graph is planar.
   */
  inline campion::diplomat::maybe_null<const campion::graph::KuratowskiSubdivision*> subdivision() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::graph::capi::PlanarityOutcome* AsFFI() const;
    inline campion::graph::capi::PlanarityOutcome* AsFFI();
    inline static const campion::graph::PlanarityOutcome* FromFFI(const campion::graph::capi::PlanarityOutcome* ptr);
    inline static campion::graph::PlanarityOutcome* FromFFI(campion::graph::capi::PlanarityOutcome* ptr);
    inline static void operator delete(void* ptr);
private:
    PlanarityOutcome() = delete;
    PlanarityOutcome(const campion::graph::PlanarityOutcome&) = delete;
    PlanarityOutcome(campion::graph::PlanarityOutcome&&) noexcept = delete;
    PlanarityOutcome operator=(const campion::graph::PlanarityOutcome&) = delete;
    PlanarityOutcome operator=(campion::graph::PlanarityOutcome&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_PlanarityOutcome_D_HPP
