#ifndef CAMPION_network_Betweenness_D_HPP
#define CAMPION_network_Betweenness_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::network {
namespace capi {
    struct Betweenness;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * Each node's and each edge's betweenness.
 */
class Betweenness {
public:

  inline campion::diplomat::span<const double> per_node() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Per edge, its betweenness. Each of several parallel edges of the lightest
   * length has the whole value of the pair they join, and a heavier parallel edge
   * and a self-loop have 0.
   */
  inline campion::diplomat::span<const double> per_edge() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The largest node betweenness, or 0 without nodes.
   */
  inline double maximum() const;

    inline const campion::network::capi::Betweenness* AsFFI() const;
    inline campion::network::capi::Betweenness* AsFFI();
    inline static const campion::network::Betweenness* FromFFI(const campion::network::capi::Betweenness* ptr);
    inline static campion::network::Betweenness* FromFFI(campion::network::capi::Betweenness* ptr);
    inline static void operator delete(void* ptr);
private:
    Betweenness() = delete;
    Betweenness(const campion::network::Betweenness&) = delete;
    Betweenness(campion::network::Betweenness&&) noexcept = delete;
    Betweenness operator=(const campion::network::Betweenness&) = delete;
    Betweenness operator=(campion::network::Betweenness&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_network_Betweenness_D_HPP
