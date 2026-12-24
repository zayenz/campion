#ifndef CAMPION_shop_scheduling_Shop_D_HPP
#define CAMPION_shop_scheduling_Shop_D_HPP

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
    enum Shop {
      Shop_Flow = 0,
      Shop_Job = 1,
      Shop_Open = 2,
    };

    typedef struct Shop_option {union { Shop ok; }; bool is_ok; } Shop_option;
} // namespace capi
} // namespace

namespace campion::shop_scheduling {
/**
 * The shop type, the α field of the α|β|γ notation.
 */
class Shop {
public:
    enum Value {
        /**
         * Every job visits every machine once, in machine id order (F).
         */
        Flow = 0,
        /**
         * Each job visits its machines in its own route order (J).
         */
        Job = 1,
        /**
         * Each job visits its machines in any order, which the solution chooses (O).
         */
        Open = 2,
    };

    Shop(): value(Value::Flow) {}

    // Implicit conversions between enum and ::Value
    constexpr Shop(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::shop_scheduling::capi::Shop AsFFI() const;
    inline static campion::shop_scheduling::Shop FromFFI(campion::shop_scheduling::capi::Shop c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_shop_scheduling_Shop_D_HPP
