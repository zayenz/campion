#ifndef CAMPION_project_scheduling_Scheme_D_HPP
#define CAMPION_project_scheduling_Scheme_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::project_scheduling {
namespace capi {
    enum Scheme {
      Scheme_Serial = 0,
      Scheme_Parallel = 1,
    };

    typedef struct Scheme_option {union { Scheme ok; }; bool is_ok; } Scheme_option;
} // namespace capi
} // namespace

namespace campion::project_scheduling {
/**
 * A schedule-generation scheme.
 */
class Scheme {
public:
    enum Value {
        /**
         * The serial scheme, which builds active schedules.
         */
        Serial = 0,
        /**
         * The parallel scheme, which builds non-delay schedules.
         */
        Parallel = 1,
    };

    Scheme(): value(Value::Serial) {}

    // Implicit conversions between enum and ::Value
    constexpr Scheme(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::project_scheduling::capi::Scheme AsFFI() const;
    inline static campion::project_scheduling::Scheme FromFFI(campion::project_scheduling::capi::Scheme c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_project_scheduling_Scheme_D_HPP
