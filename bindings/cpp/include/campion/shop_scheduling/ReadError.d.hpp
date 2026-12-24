#ifndef CAMPION_shop_scheduling_ReadError_D_HPP
#define CAMPION_shop_scheduling_ReadError_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::shop_scheduling {
namespace capi {
    enum ReadError {
      ReadError_Layout = 0,
      ReadError_Model = 1,
      ReadError_SeveralInstances = 2,
      ReadError_Panic = 3,
    };

    typedef struct ReadError_option {union { ReadError ok; }; bool is_ok; } ReadError_option;
} // namespace capi
} // namespace

namespace campion::shop_scheduling {
/**
 * Why a reader refused a file.
 */
class ReadError {
public:
    enum Value {
        /**
         * The file does not have the layout of the format.
         */
        Layout = 0,
        /**
         * The builder refused the file's values, for a reason that `BuildError` names.
         */
        Model = 1,
        /**
         * The file holds several instances, and the reader returns one.
         */
        SeveralInstances = 2,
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

    inline campion::shop_scheduling::capi::ReadError AsFFI() const;
    inline static campion::shop_scheduling::ReadError FromFFI(campion::shop_scheduling::capi::ReadError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_shop_scheduling_ReadError_D_HPP
