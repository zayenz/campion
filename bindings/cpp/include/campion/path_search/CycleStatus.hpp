#ifndef CAMPION_path_search_CycleStatus_HPP
#define CAMPION_path_search_CycleStatus_HPP

#include "CycleStatus.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::path_search {
namespace capi {

} // namespace capi
} // namespace

inline campion::path_search::capi::CycleStatus campion::path_search::CycleStatus::AsFFI() const {
    return static_cast<campion::path_search::capi::CycleStatus>(value);
}

inline campion::path_search::CycleStatus campion::path_search::CycleStatus::FromFFI(campion::path_search::capi::CycleStatus c_enum) {
    switch (c_enum) {
        case campion::path_search::capi::CycleStatus_Optimal:
        case campion::path_search::capi::CycleStatus_Infeasible:
            return static_cast<campion::path_search::CycleStatus::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_path_search_CycleStatus_HPP
