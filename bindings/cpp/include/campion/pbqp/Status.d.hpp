#ifndef CAMPION_pbqp_Status_D_HPP
#define CAMPION_pbqp_Status_D_HPP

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
    enum Status {
      Status_Optimal = 0,
      Status_Feasible = 1,
      Status_Infeasible = 2,
      Status_Unknown = 3,
    };

    typedef struct Status_option {union { Status ok; }; bool is_ok; } Status_option;
} // namespace capi
} // namespace

namespace campion::pbqp {
/**
 * How a solve ended.
 */
class Status {
public:
    enum Value {
        /**
         * The solver proved that its solution has the lowest cost. For `double`
         * costs this means best under floating-point arithmetic, and it is
         * never certified.
         */
        Optimal = 0,
        /**
         * The solver found a solution but did not prove it optimal.
         */
        Feasible = 1,
        /**
         * The solver proved that every assignment has infinite cost.
         */
        Infeasible = 2,
        /**
         * The solver stopped without a solution or a proof.
         */
        Unknown = 3,
    };

    Status(): value(Value::Optimal) {}

    // Implicit conversions between enum and ::Value
    constexpr Status(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::pbqp::capi::Status AsFFI() const;
    inline static campion::pbqp::Status FromFFI(campion::pbqp::capi::Status c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_pbqp_Status_D_HPP
