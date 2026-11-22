#ifndef CAMPION_clique_Direction_HPP
#define CAMPION_clique_Direction_HPP

#include "Direction.d.hpp"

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

} // namespace capi
} // namespace

inline campion::clique::capi::Direction campion::clique::Direction::AsFFI() const {
    return static_cast<campion::clique::capi::Direction>(value);
}

inline campion::clique::Direction campion::clique::Direction::FromFFI(campion::clique::capi::Direction c_enum) {
    switch (c_enum) {
        case campion::clique::capi::Direction_Minimise:
        case campion::clique::capi::Direction_Maximise:
            return static_cast<campion::clique::Direction::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_clique_Direction_HPP
