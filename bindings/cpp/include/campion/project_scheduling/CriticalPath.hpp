#ifndef CAMPION_project_scheduling_CriticalPath_HPP
#define CAMPION_project_scheduling_CriticalPath_HPP

#include "CriticalPath.d.hpp"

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
    extern "C" {

    size_t campion_project_scheduling_CriticalPath_first(const campion::project_scheduling::capi::CriticalPath* self);

    campion::diplomat::capi::DiplomatUsizeView campion_project_scheduling_CriticalPath_precedences(const campion::project_scheduling::capi::CriticalPath* self);

    void campion_project_scheduling_CriticalPath_destroy(CriticalPath* self);

    } // extern "C"
} // namespace capi
} // namespace

inline size_t campion::project_scheduling::CriticalPath::first() const {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_CriticalPath_first(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const size_t> campion::project_scheduling::CriticalPath::precedences() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_CriticalPath_precedences(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline const campion::project_scheduling::capi::CriticalPath* campion::project_scheduling::CriticalPath::AsFFI() const {
    return reinterpret_cast<const campion::project_scheduling::capi::CriticalPath*>(this);
}

inline campion::project_scheduling::capi::CriticalPath* campion::project_scheduling::CriticalPath::AsFFI() {
    return reinterpret_cast<campion::project_scheduling::capi::CriticalPath*>(this);
}

inline const campion::project_scheduling::CriticalPath* campion::project_scheduling::CriticalPath::FromFFI(const campion::project_scheduling::capi::CriticalPath* ptr) {
    return reinterpret_cast<const campion::project_scheduling::CriticalPath*>(ptr);
}

inline campion::project_scheduling::CriticalPath* campion::project_scheduling::CriticalPath::FromFFI(campion::project_scheduling::capi::CriticalPath* ptr) {
    return reinterpret_cast<campion::project_scheduling::CriticalPath*>(ptr);
}

inline void campion::project_scheduling::CriticalPath::operator delete(void* ptr) {
    campion::project_scheduling::capi::campion_project_scheduling_CriticalPath_destroy(reinterpret_cast<campion::project_scheduling::capi::CriticalPath*>(ptr));
}


#endif // CAMPION_project_scheduling_CriticalPath_HPP
