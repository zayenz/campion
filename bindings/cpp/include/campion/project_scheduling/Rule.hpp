#ifndef CAMPION_project_scheduling_Rule_HPP
#define CAMPION_project_scheduling_Rule_HPP

#include "Rule.d.hpp"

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

inline campion::project_scheduling::capi::Rule campion::project_scheduling::Rule::AsFFI() const {
    return static_cast<campion::project_scheduling::capi::Rule>(value);
}

inline campion::project_scheduling::Rule campion::project_scheduling::Rule::FromFFI(campion::project_scheduling::capi::Rule c_enum) {
    switch (c_enum) {
        case campion::project_scheduling::capi::Rule_Lft:
        case campion::project_scheduling::capi::Rule_Lst:
        case campion::project_scheduling::capi::Rule_Mts:
        case campion::project_scheduling::capi::Rule_Grpw:
            return static_cast<campion::project_scheduling::Rule::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_project_scheduling_Rule_HPP
