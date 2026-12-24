#ifndef CAMPION_shop_scheduling_Rule_D_HPP
#define CAMPION_shop_scheduling_Rule_D_HPP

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
    enum Rule {
      Rule_Spt = 0,
      Rule_Lpt = 1,
      Rule_Mwkr = 2,
      Rule_Lwkr = 3,
    };

    typedef struct Rule_option {union { Rule ok; }; bool is_ok; } Rule_option;
} // namespace capi
} // namespace

namespace campion::shop_scheduling {
/**
 * The dispatching rule of Giffler and Thompson's algorithm, which picks the operation
 * to schedule from the conflict set. Ties go to the lowest operation id.
 */
class Rule {
public:
    enum Value {
        /**
         * Shortest processing time.
         */
        Spt = 0,
        /**
         * Longest processing time.
         */
        Lpt = 1,
        /**
         * Most work remaining in the job, the operation's own included. Rust's default.
         */
        Mwkr = 2,
        /**
         * Least work remaining in the job, the operation's own included.
         */
        Lwkr = 3,
    };

    Rule(): value(Value::Spt) {}

    // Implicit conversions between enum and ::Value
    constexpr Rule(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::shop_scheduling::capi::Rule AsFFI() const;
    inline static campion::shop_scheduling::Rule FromFFI(campion::shop_scheduling::capi::Rule c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_shop_scheduling_Rule_D_HPP
