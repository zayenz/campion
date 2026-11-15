#ifndef CAMPION_stable_matching_ReadError_D_HPP
#define CAMPION_stable_matching_ReadError_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::stable_matching {
namespace capi {
    enum ReadError {
      ReadError_Layout = 0,
      ReadError_Model = 1,
      ReadError_UnlistedWeight = 2,
      ReadError_RepeatedWeight = 3,
      ReadError_MissingWeight = 4,
      ReadError_OtherKind = 5,
      ReadError_Panic = 6,
    };

    typedef struct ReadError_option {union { ReadError ok; }; bool is_ok; } ReadError_option;
} // namespace capi
} // namespace

namespace campion::stable_matching {
/**
 * Why `read` refused a file.
 */
class ReadError {
public:
    enum Value {
        /**
         * The file does not have the layout of the format.
         */
        Layout = 0,
        /**
         * The file's lists are refused, for a reason that `ModelError` names.
         */
        Model = 1,
        /**
         * A weight line names a pair that is not acceptable.
         */
        UnlistedWeight = 2,
        /**
         * A weight line names a pair that an earlier line gave a weight.
         */
        RepeatedWeight = 3,
        /**
         * The file has weights, but none for some acceptable pair.
         */
        MissingWeight = 4,
        /**
         * The file holds the other kind of instance: a roommates file read as a
         * two-sided instance, or a marriage or hospitals file read as roommates.
         */
        OtherKind = 5,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 6,
    };

    ReadError(): value(Value::Layout) {}

    // Implicit conversions between enum and ::Value
    constexpr ReadError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::stable_matching::capi::ReadError AsFFI() const;
    inline static campion::stable_matching::ReadError FromFFI(campion::stable_matching::capi::ReadError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_stable_matching_ReadError_D_HPP
