#ifndef CAMPION_stable_matching_Objective_D_HPP
#define CAMPION_stable_matching_Objective_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::stable_matching {
namespace capi {
    enum Objective {
      Objective_Egalitarian = 0,
      Objective_Weight = 1,
    };

    typedef struct Objective_option {union { Objective ok; }; bool is_ok; } Objective_option;
} // namespace capi
} // namespace

namespace campion::stable_matching {
/**
 * What `optimal` minimises.
 */
class Objective {
public:
    enum Value {
        /**
         * The sum of every matched agent's rank of its partner, counting from one.
         */
        Egalitarian = 0,
        /**
         * The total weight of the pairs.
         */
        Weight = 1,
    };

    Objective(): value(Value::Egalitarian) {}

    // Implicit conversions between enum and ::Value
    constexpr Objective(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::stable_matching::capi::Objective AsFFI() const;
    inline static campion::stable_matching::Objective FromFFI(campion::stable_matching::capi::Objective c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_stable_matching_Objective_D_HPP
