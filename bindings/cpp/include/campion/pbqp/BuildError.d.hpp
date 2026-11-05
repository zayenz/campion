#ifndef CAMPION_pbqp_BuildError_D_HPP
#define CAMPION_pbqp_BuildError_D_HPP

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
    enum BuildError {
      BuildError_EmptyDomain = 0,
      BuildError_InvalidCost = 1,
      BuildError_MatrixSize = 2,
      BuildError_UnknownNode = 3,
      BuildError_UnknownMatrix = 4,
      BuildError_SelfEdge = 5,
      BuildError_MatrixShape = 6,
      BuildError_OptionLabelCount = 7,
      BuildError_CostRange = 8,
      BuildError_Digits = 9,
      BuildError_InvalidLabel = 10,
      BuildError_Panic = 11,
    };

    typedef struct BuildError_option {union { BuildError ok; }; bool is_ok; } BuildError_option;
} // namespace capi
} // namespace

namespace campion::pbqp {
/**
 * Why a builder refused a call.
 *
 * To forbid a choice, use `INF` as an `int64_t` cost and
 * `std::numeric_limits<double>::infinity()` as a `double` cost. `INF` in a
 * `double` array is an ordinary large number.
 */
class BuildError {
public:
    enum Value {
        /**
         * A node has no options.
         */
        EmptyDomain = 0,
        /**
         * A cost is NaN or negative infinity.
         */
        InvalidCost = 1,
        /**
         * A matrix does not have `rows * cols` costs.
         */
        MatrixSize = 2,
        /**
         * A node id does not belong to this builder.
         */
        UnknownNode = 3,
        /**
         * A matrix id does not belong to this builder.
         */
        UnknownMatrix = 4,
        /**
         * An edge has the same node at both ends.
         */
        SelfEdge = 5,
        /**
         * A matrix does not fit the options of its edge's nodes.
         */
        MatrixShape = 6,
        /**
         * A node has a different number of options and option labels.
         */
        OptionLabelCount = 7,
        /**
         * The finite costs are so large that a sum could reach infinity.
         */
        CostRange = 8,
        /**
         * A decimal scale is above 18.
         */
        Digits = 9,
        /**
         * A label is not valid UTF-8.
         */
        InvalidLabel = 10,
        /**
         * Campion panicked, which is a bug. Discard this builder.
         */
        Panic = 11,
    };

    BuildError(): value(Value::EmptyDomain) {}

    // Implicit conversions between enum and ::Value
    constexpr BuildError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::pbqp::capi::BuildError AsFFI() const;
    inline static campion::pbqp::BuildError FromFFI(campion::pbqp::capi::BuildError c_enum);
private:
    Value value;
};


/// The `int64_t` cost that forbids a choice.
inline constexpr int64_t INF = INT64_MAX;
} // namespace
#endif // CAMPION_pbqp_BuildError_D_HPP
