#ifndef CAMPION_project_scheduling_Rule_D_HPP
#define CAMPION_project_scheduling_Rule_D_HPP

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
    enum Rule {
      Rule_Lft = 0,
      Rule_Lst = 1,
      Rule_Mts = 2,
      Rule_Grpw = 3,
    };

    typedef struct Rule_option {union { Rule ok; }; bool is_ok; } Rule_option;
} // namespace capi
} // namespace

namespace campion::project_scheduling {
/**
 * The priority rule of a schedule-generation scheme. Ties go to the activity of
 * lowest id.
 */
class Rule {
public:
    enum Value {
        /**
         * Latest finish time: the smallest latest start plus duration first.
         */
        Lft = 0,
        /**
         * Latest start time: the smallest latest start first.
         */
        Lst = 1,
        /**
         * Most total successors: the activity that precedes the most others, directly
         * or not, first.
         */
        Mts = 2,
        /**
         * Greatest rank positional weight: the largest own duration plus immediate
         * successors' durations first.
         */
        Grpw = 3,
    };

    Rule(): value(Value::Lft) {}

    // Implicit conversions between enum and ::Value
    constexpr Rule(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::project_scheduling::capi::Rule AsFFI() const;
    inline static campion::project_scheduling::Rule FromFFI(campion::project_scheduling::capi::Rule c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_project_scheduling_Rule_D_HPP
