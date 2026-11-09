#ifndef CAMPION_pbqp_AssumptionKind_HPP
#define CAMPION_pbqp_AssumptionKind_HPP

#include "AssumptionKind.d.hpp"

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

inline campion::pbqp::capi::AssumptionKind campion::pbqp::AssumptionKind::AsFFI() const {
    return static_cast<campion::pbqp::capi::AssumptionKind>(value);
}

inline campion::pbqp::AssumptionKind campion::pbqp::AssumptionKind::FromFFI(campion::pbqp::capi::AssumptionKind c_enum) {
    switch (c_enum) {
        case campion::pbqp::capi::AssumptionKind_Assign:
        case campion::pbqp::capi::AssumptionKind_Remove:
            return static_cast<campion::pbqp::AssumptionKind::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_pbqp_AssumptionKind_HPP
