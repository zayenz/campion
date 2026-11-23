#ifndef CAMPION_graph_Ratio_D_HPP
#define CAMPION_graph_Ratio_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::graph {
namespace capi {
    struct Ratio {
      int64_t numerator;
      int64_t denominator;
    };

    typedef struct Ratio_option {union { Ratio ok; }; bool is_ok; } Ratio_option;
} // namespace capi
} // namespace


namespace campion::graph {
/**
 * An exact ratio in lowest terms, with a positive denominator.
 */
struct Ratio {
    int64_t numerator;
    int64_t denominator;

    inline campion::graph::capi::Ratio AsFFI() const;
    inline static campion::graph::Ratio FromFFI(campion::graph::capi::Ratio c_struct);
};

} // namespace
#endif // CAMPION_graph_Ratio_D_HPP
