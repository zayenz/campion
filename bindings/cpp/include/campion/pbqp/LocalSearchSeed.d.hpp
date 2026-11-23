#ifndef CAMPION_pbqp_LocalSearchSeed_D_HPP
#define CAMPION_pbqp_LocalSearchSeed_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::pbqp {
namespace capi {
    struct LocalSearchSeed {
      uint64_t moves;
    };

    typedef struct LocalSearchSeed_option {union { LocalSearchSeed ok; }; bool is_ok; } LocalSearchSeed_option;
} // namespace capi
} // namespace


namespace campion::pbqp {
/**
 * The local search of `pbqp.dfs_bab_wdeg_edac_ls`: descent that
 * improves the RN seed within `moves` moves before the search starts.
 * Passed to `solve_exact` or `solve_exact_with_proof` in place of an
 * `ExactConfig`, it runs that configuration with this budget, which must
 * be positive. Moves are not search nodes, so no limit counts them.
 */
struct LocalSearchSeed {
    uint64_t moves;

    inline campion::pbqp::capi::LocalSearchSeed AsFFI() const;
    inline static campion::pbqp::LocalSearchSeed FromFFI(campion::pbqp::capi::LocalSearchSeed c_struct);
};

} // namespace
#endif // CAMPION_pbqp_LocalSearchSeed_D_HPP
