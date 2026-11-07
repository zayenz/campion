#ifndef CAMPION_graph_ForestError_D_HPP
#define CAMPION_graph_ForestError_D_HPP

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
    enum ForestError {
      ForestError_WeightCount = 0,
      ForestError_InvalidWeight = 1,
      ForestError_Overflow = 2,
      ForestError_Panic = 3,
    };

    typedef struct ForestError_option {union { ForestError ok; }; bool is_ok; } ForestError_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Why `minimum_spanning_forest` returned no forest.
 *
 * To forbid an edge, use `INF` as an `int64_t` weight and
 * `std::numeric_limits<double>::infinity()` as a `double` weight. `INF` in a
 * `double` span is an ordinary large number.
 */
class ForestError {
public:
    enum Value {
        /**
         * The weight span does not have one weight per edge.
         */
        WeightCount = 0,
        /**
         * A weight is NaN or negative infinity.
         */
        InvalidWeight = 1,
        /**
         * The forest's non-negative weights, or the magnitudes of its negative
         * weights, sum to the magnitude of infinity or more. Each part is judged
         * alone, so a forest is refused even when its total would fit.
         */
        Overflow = 2,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 3,
    };

    ForestError(): value(Value::WeightCount) {}

    // Implicit conversions between enum and ::Value
    constexpr ForestError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::ForestError AsFFI() const;
    inline static campion::graph::ForestError FromFFI(campion::graph::capi::ForestError c_enum);
private:
    Value value;
};


/// The `int64_t` weight that forbids an edge.
inline constexpr int64_t INF = INT64_MAX;
} // namespace
#endif // CAMPION_graph_ForestError_D_HPP
