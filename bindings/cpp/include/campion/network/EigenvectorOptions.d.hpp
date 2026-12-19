#ifndef CAMPION_network_EigenvectorOptions_D_HPP
#define CAMPION_network_EigenvectorOptions_D_HPP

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
struct EigenvectorOptions;
} // namespace network
} // namespace campion



namespace campion::network {
namespace capi {
    struct EigenvectorOptions {
      double tolerance;
      uint64_t max_iterations;
    };

    typedef struct EigenvectorOptions_option {union { EigenvectorOptions ok; }; bool is_ok; } EigenvectorOptions_option;
} // namespace capi
} // namespace


namespace campion::network {
/**
 * The stopping rule of eigenvector centrality: the solve stops when the residual is
 * at most `tolerance` times the eigenvalue, or after `max_iterations` steps.
 */
struct EigenvectorOptions {
    double tolerance;
    uint64_t max_iterations;

  /**
   * Rust's defaults: tolerance 1e-12 and 10,000 steps.
   */
  inline static campion::network::EigenvectorOptions defaults();

    inline campion::network::capi::EigenvectorOptions AsFFI() const;
    inline static campion::network::EigenvectorOptions FromFFI(campion::network::capi::EigenvectorOptions c_struct);
};

} // namespace
#endif // CAMPION_network_EigenvectorOptions_D_HPP
