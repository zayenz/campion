#ifndef CAMPION_graph_CutTreeError_D_HPP
#define CAMPION_graph_CutTreeError_D_HPP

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
    enum CutTreeError {
      CutTreeError_WeightCount = 0,
      CutTreeError_InvalidWeight = 1,
      CutTreeError_Overflow = 2,
      CutTreeError_Panic = 3,
    };

    typedef struct CutTreeError_option {union { CutTreeError ok; }; bool is_ok; } CutTreeError_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Why `minimum_cut_tree` returned no tree.
 */
class CutTreeError {
public:
    enum Value {
        /**
         * The weight span does not have one weight per edge.
         */
        WeightCount = 0,
        /**
         * A weight is NaN, infinite or negative, even on a self-loop.
         */
        InvalidWeight = 1,
        /**
         * With T the total of the weights of edges that are not self-loops, 4T is
         * not finite. So the largest `int64_t` total accepted is 2^61 - 1.
         */
        Overflow = 2,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 3,
    };

    CutTreeError(): value(Value::WeightCount) {}

    // Implicit conversions between enum and ::Value
    constexpr CutTreeError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::CutTreeError AsFFI() const;
    inline static campion::graph::CutTreeError FromFFI(campion::graph::capi::CutTreeError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_CutTreeError_D_HPP
