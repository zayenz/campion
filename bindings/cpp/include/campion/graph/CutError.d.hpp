#ifndef CAMPION_graph_CutError_D_HPP
#define CAMPION_graph_CutError_D_HPP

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
    enum CutError {
      CutError_WeightCount = 0,
      CutError_InvalidWeight = 1,
      CutError_TooFewNodes = 2,
      CutError_Overflow = 3,
      CutError_Panic = 4,
    };

    typedef struct CutError_option {union { CutError ok; }; bool is_ok; } CutError_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Why `global_minimum_cut` returned no outcome.
 */
class CutError {
public:
    enum Value {
        /**
         * The weight span does not have one weight per edge.
         */
        WeightCount = 0,
        /**
         * A weight is NaN, negative infinity or negative, even on a self-loop.
         */
        InvalidWeight = 1,
        /**
         * The graph has fewer than two nodes, so it has no cut.
         */
        TooFewNodes = 2,
        /**
         * Let T be the total of the finite weights of edges that are not
         * self-loops. On a `Graph`, 2T is not finite, so the largest `int64_t`
         * total accepted is 2^62 - 1. On a `Digraph`, 4T' is not finite, where T'
         * adds 2T for each infinite edge that is not a self-loop, so with no
         * infinite edge the largest `int64_t` total accepted is 2^61 - 1. Either
         * holds even when the cut would be smaller.
         */
        Overflow = 3,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 4,
    };

    CutError(): value(Value::WeightCount) {}

    // Implicit conversions between enum and ::Value
    constexpr CutError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::CutError AsFFI() const;
    inline static campion::graph::CutError FromFFI(campion::graph::capi::CutError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_CutError_D_HPP
