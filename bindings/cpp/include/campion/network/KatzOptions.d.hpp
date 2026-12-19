#ifndef CAMPION_network_KatzOptions_D_HPP
#define CAMPION_network_KatzOptions_D_HPP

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
namespace network {
struct KatzOptions;
} // namespace network
} // namespace campion



namespace campion::network {
namespace capi {
    struct KatzOptions {
      double alpha;
      double beta;
      double tolerance;
      uint64_t max_iterations;
    };

    typedef struct KatzOptions_option {union { KatzOptions ok; }; bool is_ok; } KatzOptions_option;
} // namespace capi
} // namespace


namespace campion::network {
/**
 * The options of Katz centrality x = alpha Aᵀx + beta: the attenuation `alpha`,
 * finite and non-negative, the finite base score `beta`, and the stopping rule. The
 * solve stops when the residual is at most `tolerance` times the largest score's
 * magnitude, and fails with `NotConverged` after `max_iterations` steps.
 */
struct KatzOptions {
    double alpha;
    double beta;
    double tolerance;
    uint64_t max_iterations;

  /**
   * Rust's defaults: alpha 0.1, beta 1, tolerance 1e-12 and 1000 steps.
   */
  inline static campion::network::KatzOptions defaults();

    inline campion::network::capi::KatzOptions AsFFI() const;
    inline static campion::network::KatzOptions FromFFI(campion::network::capi::KatzOptions c_struct);
};

} // namespace
#endif // CAMPION_network_KatzOptions_D_HPP
