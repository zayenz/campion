#ifndef CAMPION_network_PageRankOptions_D_HPP
#define CAMPION_network_PageRankOptions_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Dangling.d.hpp"
namespace campion {
namespace network {
struct PageRankOptions;
class Dangling;
} // namespace network
} // namespace campion



namespace campion::network {
namespace capi {
    struct PageRankOptions {
      double alpha;
      campion::network::capi::Dangling dangling;
      double tolerance;
      uint64_t max_iterations;
    };

    typedef struct PageRankOptions_option {union { PageRankOptions ok; }; bool is_ok; } PageRankOptions_option;
} // namespace capi
} // namespace


namespace campion::network {
/**
 * The options of PageRank: the probability `alpha` of following a link, strictly
 * between 0 and 1, the dangling policy, and the stopping rule. The solve stops when
 * the residual is at most the node count times `tolerance`, or after
 * `max_iterations` steps.
 */
struct PageRankOptions {
    double alpha;
    campion::network::Dangling dangling;
    double tolerance;
    uint64_t max_iterations;

  /**
   * Rust's defaults: alpha 0.85, dangling along the personalisation, tolerance
   * 1e-12 and 1000 steps.
   */
  inline static campion::network::PageRankOptions defaults();

    inline campion::network::capi::PageRankOptions AsFFI() const;
    inline static campion::network::PageRankOptions FromFFI(campion::network::capi::PageRankOptions c_struct);
};

} // namespace
#endif // CAMPION_network_PageRankOptions_D_HPP
