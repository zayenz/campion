#ifndef CAMPION_network_LeidenOptions_D_HPP
#define CAMPION_network_LeidenOptions_D_HPP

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
#include "Objective.d.hpp"
namespace campion {
namespace graph {
struct Ratio;
} // namespace graph
} // namespace campion
namespace campion {
namespace network {
struct LeidenOptions;
class Objective;
} // namespace network
} // namespace campion



namespace campion::network {
namespace capi {
    struct LeidenOptions {
      campion::network::capi::Objective objective;
      campion::graph::capi::Ratio resolution;
      uint64_t seed;
    };

    typedef struct LeidenOptions_option {union { LeidenOptions ok; }; bool is_ok; } LeidenOptions_option;
} // namespace capi
} // namespace


namespace campion::network {
/**
 * The options of Leiden: the quality, the resolution, at least zero, and the seed of
 * the visiting orders and of refinement's draws.
 */
struct LeidenOptions {
    campion::network::Objective objective;
    campion::graph::Ratio resolution;
    uint64_t seed;

  /**
   * Rust's defaults: modularity, resolution 1 and seed 0.
   */
  inline static campion::network::LeidenOptions defaults();

    inline campion::network::capi::LeidenOptions AsFFI() const;
    inline static campion::network::LeidenOptions FromFFI(campion::network::capi::LeidenOptions c_struct);
};

} // namespace
#endif // CAMPION_network_LeidenOptions_D_HPP
