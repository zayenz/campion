#ifndef CAMPION_clustering_ReadError_D_HPP
#define CAMPION_clustering_ReadError_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::clustering {
namespace capi {
    enum ReadError {
      ReadError_Layout = 0,
      ReadError_NoPoints = 1,
      ReadError_RaggedRow = 2,
      ReadError_Panic = 3,
    };

    typedef struct ReadError_option {union { ReadError ok; }; bool is_ok; } ReadError_option;
} // namespace capi
} // namespace

namespace campion::clustering {
/**
 * Why a points file could not be read.
 */
class ReadError {
public:
    enum Value {
        /**
         * A line is not a point of numbers separated by spaces or tabs, or a number is
         * not finite.
         */
        Layout = 0,
        /**
         * The file holds no point.
         */
        NoPoints = 1,
        /**
         * A point has another number of coordinates than the first.
         */
        RaggedRow = 2,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 3,
    };

    ReadError(): value(Value::Layout) {}

    // Implicit conversions between enum and ::Value
    constexpr ReadError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::clustering::capi::ReadError AsFFI() const;
    inline static campion::clustering::ReadError FromFFI(campion::clustering::capi::ReadError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_clustering_ReadError_D_HPP
