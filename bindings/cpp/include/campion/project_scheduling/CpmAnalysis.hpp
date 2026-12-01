#ifndef CAMPION_project_scheduling_CpmAnalysis_HPP
#define CAMPION_project_scheduling_CpmAnalysis_HPP

#include "CpmAnalysis.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "CriticalPath.hpp"


namespace campion::project_scheduling {
namespace capi {
    extern "C" {

    int64_t campion_project_scheduling_CpmAnalysis_duration(const campion::project_scheduling::capi::CpmAnalysis* self);

    campion::diplomat::capi::DiplomatI64View campion_project_scheduling_CpmAnalysis_earliest_starts(const campion::project_scheduling::capi::CpmAnalysis* self);

    campion::diplomat::capi::DiplomatI64View campion_project_scheduling_CpmAnalysis_latest_starts(const campion::project_scheduling::capi::CpmAnalysis* self);

    campion::diplomat::capi::DiplomatI64View campion_project_scheduling_CpmAnalysis_slacks(const campion::project_scheduling::capi::CpmAnalysis* self);

    const campion::project_scheduling::capi::CriticalPath* campion_project_scheduling_CpmAnalysis_critical_path(const campion::project_scheduling::capi::CpmAnalysis* self);

    void campion_project_scheduling_CpmAnalysis_destroy(CpmAnalysis* self);

    } // extern "C"
} // namespace capi
} // namespace

inline int64_t campion::project_scheduling::CpmAnalysis::duration() const {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_CpmAnalysis_duration(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const int64_t> campion::project_scheduling::CpmAnalysis::earliest_starts() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_CpmAnalysis_earliest_starts(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::project_scheduling::CpmAnalysis::latest_starts() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_CpmAnalysis_latest_starts(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::project_scheduling::CpmAnalysis::slacks() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_CpmAnalysis_slacks(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::maybe_null<const campion::project_scheduling::CriticalPath*> campion::project_scheduling::CpmAnalysis::critical_path() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_CpmAnalysis_critical_path(this->AsFFI());
    return campion::project_scheduling::CriticalPath::FromFFI(result);
}

inline const campion::project_scheduling::capi::CpmAnalysis* campion::project_scheduling::CpmAnalysis::AsFFI() const {
    return reinterpret_cast<const campion::project_scheduling::capi::CpmAnalysis*>(this);
}

inline campion::project_scheduling::capi::CpmAnalysis* campion::project_scheduling::CpmAnalysis::AsFFI() {
    return reinterpret_cast<campion::project_scheduling::capi::CpmAnalysis*>(this);
}

inline const campion::project_scheduling::CpmAnalysis* campion::project_scheduling::CpmAnalysis::FromFFI(const campion::project_scheduling::capi::CpmAnalysis* ptr) {
    return reinterpret_cast<const campion::project_scheduling::CpmAnalysis*>(ptr);
}

inline campion::project_scheduling::CpmAnalysis* campion::project_scheduling::CpmAnalysis::FromFFI(campion::project_scheduling::capi::CpmAnalysis* ptr) {
    return reinterpret_cast<campion::project_scheduling::CpmAnalysis*>(ptr);
}

inline void campion::project_scheduling::CpmAnalysis::operator delete(void* ptr) {
    campion::project_scheduling::capi::campion_project_scheduling_CpmAnalysis_destroy(reinterpret_cast<campion::project_scheduling::capi::CpmAnalysis*>(ptr));
}


#endif // CAMPION_project_scheduling_CpmAnalysis_HPP
