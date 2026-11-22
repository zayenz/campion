#ifndef CAMPION_pbqp_Direction_HPP
#define CAMPION_pbqp_Direction_HPP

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


namespace campion::pbqp {
namespace capi {

} // namespace capi
} // namespace

inline campion::pbqp::capi::Direction campion::pbqp::Direction::AsFFI() const {
    return static_cast<campion::pbqp::capi::Direction>(value);
}

inline campion::pbqp::Direction campion::pbqp::Direction::FromFFI(campion::pbqp::capi::Direction c_enum) {
    switch (c_enum) {
        case campion::pbqp::capi::Direction_Minimise:
        case campion::pbqp::capi::Direction_Maximise:
            return static_cast<campion::pbqp::Direction::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_pbqp_Direction_HPP
