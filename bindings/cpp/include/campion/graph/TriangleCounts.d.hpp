#ifndef CAMPION_graph_TriangleCounts_D_HPP
#define CAMPION_graph_TriangleCounts_D_HPP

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
    struct TriangleCounts;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * The number of triangles that hold each node, and the number in the graph.
 */
class TriangleCounts {
public:

  /**
   * Per node, the number of triangles that hold it.
   */
  inline campion::diplomat::span<const uint64_t> per_node() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The number of triangles in the graph.
   */
  inline uint64_t total() const;

    inline const campion::graph::capi::TriangleCounts* AsFFI() const;
    inline campion::graph::capi::TriangleCounts* AsFFI();
    inline static const campion::graph::TriangleCounts* FromFFI(const campion::graph::capi::TriangleCounts* ptr);
    inline static campion::graph::TriangleCounts* FromFFI(campion::graph::capi::TriangleCounts* ptr);
    inline static void operator delete(void* ptr);
private:
    TriangleCounts() = delete;
    TriangleCounts(const campion::graph::TriangleCounts&) = delete;
    TriangleCounts(campion::graph::TriangleCounts&&) noexcept = delete;
    TriangleCounts operator=(const campion::graph::TriangleCounts&) = delete;
    TriangleCounts operator=(campion::graph::TriangleCounts&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_TriangleCounts_D_HPP
