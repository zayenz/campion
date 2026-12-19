#ifndef CAMPION_network_Hits_D_HPP
#define CAMPION_network_Hits_D_HPP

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
    struct Hits;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * The hub and authority scores, each summing to 1, their common eigenvalue, the
 * residual of each, and the steps taken.
 */
class Hits {
public:

  inline campion::diplomat::span<const double> hubs() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const double> authorities() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The largest eigenvalue of both AᵀA and AAᵀ.
   */
  inline double eigenvalue() const;

  /**
   * The 2-norm residual of AAᵀh = λh for the hubs h.
   */
  inline double hub_residual() const;

  /**
   * The 2-norm residual of AᵀAa = λa for the authorities a.
   */
  inline double authority_residual() const;

  inline uint64_t iterations() const;

    inline const campion::network::capi::Hits* AsFFI() const;
    inline campion::network::capi::Hits* AsFFI();
    inline static const campion::network::Hits* FromFFI(const campion::network::capi::Hits* ptr);
    inline static campion::network::Hits* FromFFI(campion::network::capi::Hits* ptr);
    inline static void operator delete(void* ptr);
private:
    Hits() = delete;
    Hits(const campion::network::Hits&) = delete;
    Hits(campion::network::Hits&&) noexcept = delete;
    Hits operator=(const campion::network::Hits&) = delete;
    Hits operator=(campion::network::Hits&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_network_Hits_D_HPP
