#ifndef CAMPION_pbqp_Assumption_HPP
#define CAMPION_pbqp_Assumption_HPP

#include "Assumption.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "AssumptionKind.hpp"


namespace campion::pbqp {
namespace capi {

} // namespace capi
} // namespace


inline campion::pbqp::capi::Assumption campion::pbqp::Assumption::AsFFI() const {
    return campion::pbqp::capi::Assumption {
        /* .kind = */ kind.AsFFI(),
        /* .node = */ node,
        /* .option = */ option,
    };
}

inline campion::pbqp::Assumption campion::pbqp::Assumption::FromFFI(campion::pbqp::capi::Assumption c_struct) {
    return campion::pbqp::Assumption {
        /* .kind = */ campion::pbqp::AssumptionKind::FromFFI(c_struct.kind),
        /* .node = */ c_struct.node,
        /* .option = */ c_struct.option,
    };
}


#endif // CAMPION_pbqp_Assumption_HPP
