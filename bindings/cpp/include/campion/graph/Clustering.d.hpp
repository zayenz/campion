#ifndef CAMPION_graph_Clustering_D_HPP
#define CAMPION_graph_Clustering_D_HPP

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
struct Ratio;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct Clustering;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Each node's local clustering and the transitivity as exact ratios, and the average
 * clustering as a `double`. Node `v`'s local clustering is
 * `local_numerators()[v] / local_denominators()[v]`.
 */
class Clustering {
public:

  inline campion::diplomat::span<const int64_t> local_numerators() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const int64_t> local_denominators() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The mean local clustering, summed as `double`s in node-id order, or zero for a
   * graph with no nodes.
   */
  inline double average() const;

  /**
   * Three times the number of triangles over the number of connected triples, or
   * zero for a graph with no connected triple.
   */
  inline campion::graph::Ratio transitivity() const;

    inline const campion::graph::capi::Clustering* AsFFI() const;
    inline campion::graph::capi::Clustering* AsFFI();
    inline static const campion::graph::Clustering* FromFFI(const campion::graph::capi::Clustering* ptr);
    inline static campion::graph::Clustering* FromFFI(campion::graph::capi::Clustering* ptr);
    inline static void operator delete(void* ptr);
private:
    Clustering() = delete;
    Clustering(const campion::graph::Clustering&) = delete;
    Clustering(campion::graph::Clustering&&) noexcept = delete;
    Clustering operator=(const campion::graph::Clustering&) = delete;
    Clustering operator=(campion::graph::Clustering&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Clustering_D_HPP
