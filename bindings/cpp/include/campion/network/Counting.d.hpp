#ifndef CAMPION_network_Counting_D_HPP
#define CAMPION_network_Counting_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::network {
namespace capi {
    enum Counting {
      Counting_Exact = 0,
      Counting_Float = 1,
    };

    typedef struct Counting_option {union { Counting ok; }; bool is_ok; } Counting_option;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * The type that betweenness counts shortest paths in.
 */
class Counting {
public:
    enum Value {
        /**
         * 128-bit unsigned integers, exact, or the error `PathCountOverflow`.
         */
        Exact = 0,
        /**
         * `double`, which rounds above 2^53, or the error `NotFinite`.
         */
        Float = 1,
    };

    Counting(): value(Value::Exact) {}

    // Implicit conversions between enum and ::Value
    constexpr Counting(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::network::capi::Counting AsFFI() const;
    inline static campion::network::Counting FromFFI(campion::network::capi::Counting c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_network_Counting_D_HPP
