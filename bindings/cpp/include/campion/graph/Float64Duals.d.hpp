#ifndef CAMPION_graph_Float64Duals_D_HPP
#define CAMPION_graph_Float64Duals_D_HPP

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
    struct Float64Duals;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * The duals of a weighted matching. Blossom `i` holds the nodes
 * `blossom_nodes()[blossom_offsets()[i]]` up to, but not including,
 * `blossom_nodes()[blossom_offsets()[i + 1]]`, those of the blossoms
 * inside it included.
 */
class Float64Duals {
public:

  /**
   * Per node, twice its dual, so that half-integer duals of integer
   * weights stay exact.
   */
  inline campion::diplomat::span<const double> doubled_nodes() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const uint32_t> blossom_nodes() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * One offset per blossom and one more, starting with 0.
   */
  inline campion::diplomat::span<const size_t> blossom_offsets() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Per blossom, its dual, which is not doubled.
   */
  inline campion::diplomat::span<const double> blossom_duals() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::graph::capi::Float64Duals* AsFFI() const;
    inline campion::graph::capi::Float64Duals* AsFFI();
    inline static const campion::graph::Float64Duals* FromFFI(const campion::graph::capi::Float64Duals* ptr);
    inline static campion::graph::Float64Duals* FromFFI(campion::graph::capi::Float64Duals* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64Duals() = delete;
    Float64Duals(const campion::graph::Float64Duals&) = delete;
    Float64Duals(campion::graph::Float64Duals&&) noexcept = delete;
    Float64Duals operator=(const campion::graph::Float64Duals&) = delete;
    Float64Duals operator=(campion::graph::Float64Duals&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Float64Duals_D_HPP
