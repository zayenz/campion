#ifndef CAMPION_pbqp_Direction_D_HPP
#define CAMPION_pbqp_Direction_D_HPP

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
    enum Direction {
      Direction_Minimise = 0,
      Direction_Maximise = 1,
    };

    typedef struct Direction_option {union { Direction ok; }; bool is_ok; } Direction_option;
} // namespace capi
} // namespace

namespace campion::pbqp {
/**
 * Which way a problem's objective runs. PBQP always minimises.
 */
class Direction {
public:
    enum Value {
        /**
         * Lower costs are better.
         */
        Minimise = 0,
        /**
         * Higher costs are better.
         */
        Maximise = 1,
    };

    Direction(): value(Value::Minimise) {}

    // Implicit conversions between enum and ::Value
    constexpr Direction(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::pbqp::capi::Direction AsFFI() const;
    inline static campion::pbqp::Direction FromFFI(campion::pbqp::capi::Direction c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_pbqp_Direction_D_HPP
