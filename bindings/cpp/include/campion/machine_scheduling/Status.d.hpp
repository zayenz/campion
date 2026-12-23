#ifndef CAMPION_machine_scheduling_Status_D_HPP
#define CAMPION_machine_scheduling_Status_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::machine_scheduling {
namespace capi {
    enum Status {
      Status_Optimal = 0,
      Status_Feasible = 1,
    };

    typedef struct Status_option {union { Status ok; }; bool is_ok; } Status_option;
} // namespace capi
} // namespace

namespace campion::machine_scheduling {
/**
 * Whether a search proved its schedule optimal or stopped at a limit with a feasible
 * one.
 */
class Status {
public:
    enum Value {
        /**
         * The search closed every node, which proves the schedule optimal.
         */
        Optimal = 0,
        /**
         * A time or node limit stopped the search, which kept the best schedule so far.
         */
        Feasible = 1,
    };

    Status(): value(Value::Optimal) {}

    // Implicit conversions between enum and ::Value
    constexpr Status(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::machine_scheduling::capi::Status AsFFI() const;
    inline static campion::machine_scheduling::Status FromFFI(campion::machine_scheduling::capi::Status c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_machine_scheduling_Status_D_HPP
