#ifndef CAMPION_network_HitsOptions_D_HPP
#define CAMPION_network_HitsOptions_D_HPP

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
struct HitsOptions;
} // namespace network
} // namespace campion



namespace campion::network {
namespace capi {
    struct HitsOptions {
      double tolerance;
      uint64_t max_iterations;
    };

    typedef struct HitsOptions_option {union { HitsOptions ok; }; bool is_ok; } HitsOptions_option;
} // namespace capi
} // namespace


namespace campion::network {
/**
 * The stopping rule of HITS: the solve stops when every residual is at most
 * `tolerance` times its eigenvalue, and fails with `NotConverged` after
 * `max_iterations` steps.
 */
struct HitsOptions {
    double tolerance;
    uint64_t max_iterations;

  /**
   * Rust's defaults: tolerance 1e-12 and 10,000 steps.
   */
  inline static campion::network::HitsOptions defaults();

    inline campion::network::capi::HitsOptions AsFFI() const;
    inline static campion::network::HitsOptions FromFFI(campion::network::capi::HitsOptions c_struct);
};

} // namespace
#endif // CAMPION_network_HitsOptions_D_HPP
