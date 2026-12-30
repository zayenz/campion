#ifndef CAMPION_pbqp_ReadError_D_HPP
#define CAMPION_pbqp_ReadError_D_HPP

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
    enum ReadError {
      ReadError_Layout = 0,
      ReadError_NonPairwise = 1,
      ReadError_UnsupportedFunctionType = 2,
      ReadError_UnsupportedHdf5Feature = 3,
      ReadError_InvalidCost = 4,
      ReadError_CostOutOfRange = 5,
      ReadError_Model = 6,
      ReadError_Panic = 7,
    };

    typedef struct ReadError_option {union { ReadError ok; }; bool is_ok; } ReadError_option;
} // namespace capi
} // namespace

namespace campion::pbqp {
/**
 * Why a reader refused a file.
 */
class ReadError {
public:
    enum Value {
        /**
         * The file is not HDF5, is damaged, or does not hold one model in the layout of the format.
         */
        Layout = 0,
        /**
         * The model has a factor of three or more variables.
         */
        NonPairwise = 1,
        /**
         * The model uses a function type that the reader does not support.
         */
        UnsupportedFunctionType = 2,
        /**
         * The file uses a part of HDF5 that the reader does not support, such as compression.
         */
        UnsupportedHdf5Feature = 3,
        /**
         * A cost is NaN or negative infinity.
         */
        InvalidCost = 4,
        /**
         * A cost does not fit the graph's cost type.
         */
        CostOutOfRange = 5,
        /**
         * The graph refused the file's values, for a reason that `BuildError` names.
         */
        Model = 6,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 7,
    };

    ReadError(): value(Value::Layout) {}

    // Implicit conversions between enum and ::Value
    constexpr ReadError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::pbqp::capi::ReadError AsFFI() const;
    inline static campion::pbqp::ReadError FromFFI(campion::pbqp::capi::ReadError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_pbqp_ReadError_D_HPP
