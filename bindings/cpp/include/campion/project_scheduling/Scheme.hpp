#ifndef CAMPION_project_scheduling_Scheme_HPP
#define CAMPION_project_scheduling_Scheme_HPP

#include "Scheme.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::project_scheduling {
namespace capi {

} // namespace capi
} // namespace

inline campion::project_scheduling::capi::Scheme campion::project_scheduling::Scheme::AsFFI() const {
    return static_cast<campion::project_scheduling::capi::Scheme>(value);
}

inline campion::project_scheduling::Scheme campion::project_scheduling::Scheme::FromFFI(campion::project_scheduling::capi::Scheme c_enum) {
    switch (c_enum) {
        case campion::project_scheduling::capi::Scheme_Serial:
        case campion::project_scheduling::capi::Scheme_Parallel:
            return static_cast<campion::project_scheduling::Scheme::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_project_scheduling_Scheme_HPP
