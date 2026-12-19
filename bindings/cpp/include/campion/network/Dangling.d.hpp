#ifndef CAMPION_network_Dangling_D_HPP
#define CAMPION_network_Dangling_D_HPP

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
    enum Dangling {
      Dangling_Personalisation = 0,
      Dangling_Uniform = 1,
    };

    typedef struct Dangling_option {union { Dangling ok; }; bool is_ok; } Dangling_option;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * Where a node without out-links sends its PageRank score.
 */
class Dangling {
public:
    enum Value {
        /**
         * Along the personalisation, as NetworkX does.
         */
        Personalisation = 0,
        /**
         * To every node equally.
         */
        Uniform = 1,
    };

    Dangling(): value(Value::Personalisation) {}

    // Implicit conversions between enum and ::Value
    constexpr Dangling(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::network::capi::Dangling AsFFI() const;
    inline static campion::network::Dangling FromFFI(campion::network::capi::Dangling c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_network_Dangling_D_HPP
