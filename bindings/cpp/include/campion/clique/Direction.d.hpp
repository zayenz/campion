#ifndef CAMPION_clique_Direction_D_HPP
#define CAMPION_clique_Direction_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::clique {
namespace capi {
    enum Direction {
      Direction_Minimise = 0,
      Direction_Maximise = 1,
    };

    typedef struct Direction_option {union { Direction ok; }; bool is_ok; } Direction_option;
} // namespace capi
} // namespace

namespace campion::clique {
/**
 * Which way a solver's set size runs: up for maximum clique and independent set,
 * down for minimum vertex cover.
 */
class Direction {
public:
    enum Value {
        /**
         * Smaller sets are better.
         */
        Minimise = 0,
        /**
         * Larger sets are better.
         */
        Maximise = 1,
    };

    Direction(): value(Value::Minimise) {}

    // Implicit conversions between enum and ::Value
    constexpr Direction(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::clique::capi::Direction AsFFI() const;
    inline static campion::clique::Direction FromFFI(campion::clique::capi::Direction c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_clique_Direction_D_HPP
