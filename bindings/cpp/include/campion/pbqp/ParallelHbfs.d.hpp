#ifndef CAMPION_pbqp_ParallelHbfs_D_HPP
#define CAMPION_pbqp_ParallelHbfs_D_HPP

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
    struct ParallelHbfs {
      size_t threads;
    };

    typedef struct ParallelHbfs_option {union { ParallelHbfs ok; }; bool is_ok; } ParallelHbfs_option;
} // namespace capi
} // namespace


namespace campion::pbqp {
/**
 * Parallel hybrid best-first search, `pbqp.phbfs_wdeg_edac`: the
 * propagation and ordering of `DfsBabWdegEdac` searched best first by
 * `threads` worker threads that share the open nodes, while the calling
 * thread coordinates them and runs the callbacks. Passed to
 * `solve_exact` in place of an `ExactConfig`; the count must be
 * positive. Above one thread the search nodes, solutions and bounds vary
 * from run to run, but a proved optimum's cost does not. Proofs log a
 * sequential search, so no `solve_exact_with_proof` takes it. It is a
 * preview algorithm whose API may change.
 */
struct ParallelHbfs {
    size_t threads;

    inline campion::pbqp::capi::ParallelHbfs AsFFI() const;
    inline static campion::pbqp::ParallelHbfs FromFFI(campion::pbqp::capi::ParallelHbfs c_struct);
};

} // namespace
#endif // CAMPION_pbqp_ParallelHbfs_D_HPP
