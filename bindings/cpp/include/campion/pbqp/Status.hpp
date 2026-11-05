#ifndef CAMPION_pbqp_Status_HPP
#define CAMPION_pbqp_Status_HPP

#include "Status.d.hpp"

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

inline campion::pbqp::capi::Status campion::pbqp::Status::AsFFI() const {
    return static_cast<campion::pbqp::capi::Status>(value);
}

inline campion::pbqp::Status campion::pbqp::Status::FromFFI(campion::pbqp::capi::Status c_enum) {
    switch (c_enum) {
        case campion::pbqp::capi::Status_Optimal:
        case campion::pbqp::capi::Status_Feasible:
        case campion::pbqp::capi::Status_Infeasible:
        case campion::pbqp::capi::Status_Unknown:
            return static_cast<campion::pbqp::Status::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_pbqp_Status_HPP
