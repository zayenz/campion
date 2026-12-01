#ifndef CAMPION_project_scheduling_StnStatus_D_HPP
#define CAMPION_project_scheduling_StnStatus_D_HPP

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
    enum StnStatus {
      StnStatus_Consistent = 0,
      StnStatus_Inconsistent = 1,
    };

    typedef struct StnStatus_option {union { StnStatus ok; }; bool is_ok; } StnStatus_option;
} // namespace capi
} // namespace

namespace campion::project_scheduling {
/**
 * Whether a project's lags admit a schedule.
 */
class StnStatus {
public:
    enum Value {
        /**
         * Some schedule meets every lag, and the outcome holds the earliest starts.
         */
        Consistent = 0,
        /**
         * No schedule meets every lag, and the outcome holds a cycle of lags with a
         * positive total that proves it.
         */
        Inconsistent = 1,
    };

    StnStatus(): value(Value::Consistent) {}

    // Implicit conversions between enum and ::Value
    constexpr StnStatus(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::project_scheduling::capi::StnStatus AsFFI() const;
    inline static campion::project_scheduling::StnStatus FromFFI(campion::project_scheduling::capi::StnStatus c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_project_scheduling_StnStatus_D_HPP
