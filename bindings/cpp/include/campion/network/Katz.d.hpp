#ifndef CAMPION_network_Katz_D_HPP
#define CAMPION_network_Katz_D_HPP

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
    struct Katz;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * The Katz centrality, with the steps taken, the residual and its error bound.
 */
class Katz {
public:

  inline campion::diplomat::span<const double> scores() const DIPLOMAT_LIFETIME_BOUND;

  inline uint64_t iterations() const;

  /**
   * The infinity-norm residual of the scores.
   */
  inline double residual() const;

  /**
   * A bound on the largest distance of the scores from the exact ones, when alpha
   * times the largest in-degree is below one, and otherwise nothing.
   */
  inline std::optional<double> error_bound() const;

    inline const campion::network::capi::Katz* AsFFI() const;
    inline campion::network::capi::Katz* AsFFI();
    inline static const campion::network::Katz* FromFFI(const campion::network::capi::Katz* ptr);
    inline static campion::network::Katz* FromFFI(campion::network::capi::Katz* ptr);
    inline static void operator delete(void* ptr);
private:
    Katz() = delete;
    Katz(const campion::network::Katz&) = delete;
    Katz(campion::network::Katz&&) noexcept = delete;
    Katz operator=(const campion::network::Katz&) = delete;
    Katz operator=(campion::network::Katz&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_network_Katz_D_HPP
