#ifndef CAMPION_network_Closeness_D_HPP
#define CAMPION_network_Closeness_D_HPP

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
    struct Closeness;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * Each node's exact closeness and harmonic closeness, and the sum of every finite
 * distance from one node to another. Node `v`'s closeness is
 * `numerators()[v] / denominators()[v]`, in lowest terms.
 */
class Closeness {
public:

  inline campion::diplomat::span<const int64_t> numerators() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const int64_t> denominators() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Per node, the sum of 1/d over the distances d to it from the other nodes that
   * reach it.
   */
  inline campion::diplomat::span<const double> harmonic() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The exact sum of every finite distance over ordered pairs of different nodes,
   * or nothing if it exceeds `uint64_t`.
   */
  inline std::optional<uint64_t> distance_total() const;

    inline const campion::network::capi::Closeness* AsFFI() const;
    inline campion::network::capi::Closeness* AsFFI();
    inline static const campion::network::Closeness* FromFFI(const campion::network::capi::Closeness* ptr);
    inline static campion::network::Closeness* FromFFI(campion::network::capi::Closeness* ptr);
    inline static void operator delete(void* ptr);
private:
    Closeness() = delete;
    Closeness(const campion::network::Closeness&) = delete;
    Closeness(campion::network::Closeness&&) noexcept = delete;
    Closeness operator=(const campion::network::Closeness&) = delete;
    Closeness operator=(campion::network::Closeness&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_network_Closeness_D_HPP
