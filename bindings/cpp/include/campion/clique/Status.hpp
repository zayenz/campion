#ifndef CAMPION_clique_Status_HPP
#define CAMPION_clique_Status_HPP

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


namespace campion::clique {
namespace capi {

} // namespace capi
} // namespace

inline campion::clique::capi::Status campion::clique::Status::AsFFI() const {
    return static_cast<campion::clique::capi::Status>(value);
}

inline campion::clique::Status campion::clique::Status::FromFFI(campion::clique::capi::Status c_enum) {
    switch (c_enum) {
        case campion::clique::capi::Status_Optimal:
        case campion::clique::capi::Status_Feasible:
            return static_cast<campion::clique::Status::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_clique_Status_HPP
