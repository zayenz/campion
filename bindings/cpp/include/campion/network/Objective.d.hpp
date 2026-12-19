#ifndef CAMPION_network_Objective_D_HPP
#define CAMPION_network_Objective_D_HPP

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
    enum Objective {
      Objective_Modularity = 0,
      Objective_Cpm = 1,
    };

    typedef struct Objective_option {union { Objective ok; }; bool is_ok; } Objective_option;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * The quality that Leiden maximises.
 */
class Objective {
public:
    enum Value {
        Modularity = 0,
        /**
         * The constant Potts model, which penalises each pair of nodes in a community
         * by the resolution.
         */
        Cpm = 1,
    };

    Objective(): value(Value::Modularity) {}

    // Implicit conversions between enum and ::Value
    constexpr Objective(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::network::capi::Objective AsFFI() const;
    inline static campion::network::Objective FromFFI(campion::network::capi::Objective c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_network_Objective_D_HPP
