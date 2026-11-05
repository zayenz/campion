#ifndef CAMPION_pbqp_Statistics_D_HPP
#define CAMPION_pbqp_Statistics_D_HPP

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
    struct Statistics {
      uint64_t nodes;
      double elapsed;
    };

    typedef struct Statistics_option {union { Statistics ok; }; bool is_ok; } Statistics_option;
} // namespace capi
} // namespace


namespace campion::pbqp {
/**
 * The effort a solve spent: search nodes, and elapsed time in seconds.
 */
struct Statistics {
    uint64_t nodes;
    double elapsed;

    inline campion::pbqp::capi::Statistics AsFFI() const;
    inline static campion::pbqp::Statistics FromFFI(campion::pbqp::capi::Statistics c_struct);
};

} // namespace
#endif // CAMPION_pbqp_Statistics_D_HPP
