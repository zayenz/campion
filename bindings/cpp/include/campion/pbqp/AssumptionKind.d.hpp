#ifndef CAMPION_pbqp_AssumptionKind_D_HPP
#define CAMPION_pbqp_AssumptionKind_D_HPP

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
    enum AssumptionKind {
      AssumptionKind_Assign = 0,
      AssumptionKind_Remove = 1,
    };

    typedef struct AssumptionKind_option {union { AssumptionKind ok; }; bool is_ok; } AssumptionKind_option;
} // namespace capi
} // namespace

namespace campion::pbqp {
/**
 * Whether an assumption fixes its node's option or forbids it.
 */
class AssumptionKind {
public:
    enum Value {
        /**
         * The node takes the option.
         */
        Assign = 0,
        /**
         * The node does not take the option.
         */
        Remove = 1,
    };

    AssumptionKind(): value(Value::Assign) {}

    // Implicit conversions between enum and ::Value
    constexpr AssumptionKind(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::pbqp::capi::AssumptionKind AsFFI() const;
    inline static campion::pbqp::AssumptionKind FromFFI(campion::pbqp::capi::AssumptionKind c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_pbqp_AssumptionKind_D_HPP
