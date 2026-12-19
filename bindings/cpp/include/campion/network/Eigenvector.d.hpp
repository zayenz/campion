#ifndef CAMPION_network_Eigenvector_D_HPP
#define CAMPION_network_Eigenvector_D_HPP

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
    struct Eigenvector;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * The eigenvector centrality, positive with 2-norm 1, its eigenvalue and residual,
 * the steps taken, and whether the residual met the tolerance before the iteration
 * limit.
 */
class Eigenvector {
public:

  inline campion::diplomat::span<const double> scores() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The Rayleigh quotient of the scores.
   */
  inline double eigenvalue() const;

  /**
   * The 2-norm of Ax minus the eigenvalue times x.
   */
  inline double residual() const;

  inline uint64_t iterations() const;

  /**
   * Whether the residual met the tolerance; false when the iteration limit
   * stopped the solve first.
   */
  inline bool converged() const;

    inline const campion::network::capi::Eigenvector* AsFFI() const;
    inline campion::network::capi::Eigenvector* AsFFI();
    inline static const campion::network::Eigenvector* FromFFI(const campion::network::capi::Eigenvector* ptr);
    inline static campion::network::Eigenvector* FromFFI(campion::network::capi::Eigenvector* ptr);
    inline static void operator delete(void* ptr);
private:
    Eigenvector() = delete;
    Eigenvector(const campion::network::Eigenvector&) = delete;
    Eigenvector(campion::network::Eigenvector&&) noexcept = delete;
    Eigenvector operator=(const campion::network::Eigenvector&) = delete;
    Eigenvector operator=(campion::network::Eigenvector&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_network_Eigenvector_D_HPP
