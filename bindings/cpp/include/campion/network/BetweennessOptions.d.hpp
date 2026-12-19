#ifndef CAMPION_network_BetweennessOptions_D_HPP
#define CAMPION_network_BetweennessOptions_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Counting.d.hpp"
namespace campion {
namespace network {
struct BetweennessOptions;
class Counting;
} // namespace network
} // namespace campion



namespace campion::network {
namespace capi {
    struct BetweennessOptions {
      campion::network::capi::Counting counting;
      bool normalized;
      bool endpoints;
    };

    typedef struct BetweennessOptions_option {union { BetweennessOptions ok; }; bool is_ok; } BetweennessOptions_option;
} // namespace capi
} // namespace


namespace campion::network {
/**
 * The options of betweenness. `normalized` divides by the number of pairs, and
 * `endpoints` also counts each path towards the values of its two ends.
 */
struct BetweennessOptions {
    campion::network::Counting counting;
    bool normalized;
    bool endpoints;

  /**
   * Rust's defaults: exact counting, neither normalised nor counting endpoints.
   */
  inline static campion::network::BetweennessOptions defaults();

    inline campion::network::capi::BetweennessOptions AsFFI() const;
    inline static campion::network::BetweennessOptions FromFFI(campion::network::capi::BetweennessOptions c_struct);
};

} // namespace
#endif // CAMPION_network_BetweennessOptions_D_HPP
