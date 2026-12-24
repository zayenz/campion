#ifndef CAMPION_shop_scheduling_SolveError_D_HPP
#define CAMPION_shop_scheduling_SolveError_D_HPP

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
    enum SolveError {
      SolveError_WrongShop = 0,
      SolveError_WrongMachineCount = 1,
      SolveError_Panic = 2,
    };

    typedef struct SolveError_option {union { SolveError ok; }; bool is_ok; } SolveError_option;
} // namespace capi
} // namespace

namespace campion::shop_scheduling {
/**
 * Why a solve returned no result: the instance lies outside the solver's α|β|γ
 * class.
 */
class SolveError {
public:
    enum Value {
        /**
         * The solver needs another shop type, such as a flow shop.
         */
        WrongShop = 0,
        /**
         * The solver needs another number of machines, such as two.
         */
        WrongMachineCount = 1,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 2,
    };

    SolveError(): value(Value::WrongShop) {}

    // Implicit conversions between enum and ::Value
    constexpr SolveError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::shop_scheduling::capi::SolveError AsFFI() const;
    inline static campion::shop_scheduling::SolveError FromFFI(campion::shop_scheduling::capi::SolveError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_shop_scheduling_SolveError_D_HPP
