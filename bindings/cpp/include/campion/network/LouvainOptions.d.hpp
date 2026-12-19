#ifndef CAMPION_network_LouvainOptions_D_HPP
#define CAMPION_network_LouvainOptions_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "../graph/Ratio.d.hpp"
namespace campion {
namespace graph {
struct Ratio;
} // namespace graph
} // namespace campion
namespace campion {
namespace network {
struct LouvainOptions;
} // namespace network
} // namespace campion



namespace campion::network {
namespace capi {
    struct LouvainOptions {
      campion::graph::capi::Ratio resolution;
      uint64_t seed;
    };

    typedef struct LouvainOptions_option {union { LouvainOptions ok; }; bool is_ok; } LouvainOptions_option;
} // namespace capi
} // namespace


namespace campion::network {
/**
 * The options of Louvain: the resolution, at least zero, and the seed of the
 * visiting orders.
 */
struct LouvainOptions {
    campion::graph::Ratio resolution;
    uint64_t seed;

  /**
   * Rust's defaults: resolution 1 and seed 0.
   */
  inline static campion::network::LouvainOptions defaults();

    inline campion::network::capi::LouvainOptions AsFFI() const;
    inline static campion::network::LouvainOptions FromFFI(campion::network::capi::LouvainOptions c_struct);
};

} // namespace
#endif // CAMPION_network_LouvainOptions_D_HPP
