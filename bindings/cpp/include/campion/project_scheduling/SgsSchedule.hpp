#ifndef CAMPION_project_scheduling_SgsSchedule_HPP
#define CAMPION_project_scheduling_SgsSchedule_HPP

#include "SgsSchedule.d.hpp"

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

    campion::diplomat::capi::DiplomatI64View campion_project_scheduling_SgsSchedule_starts(const campion::project_scheduling::capi::SgsSchedule* self);

    int64_t campion_project_scheduling_SgsSchedule_makespan(const campion::project_scheduling::capi::SgsSchedule* self);

    int64_t campion_project_scheduling_SgsSchedule_lower_bound(const campion::project_scheduling::capi::SgsSchedule* self);

    void campion_project_scheduling_SgsSchedule_destroy(SgsSchedule* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const int64_t> campion::project_scheduling::SgsSchedule::starts() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_SgsSchedule_starts(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline int64_t campion::project_scheduling::SgsSchedule::makespan() const {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_SgsSchedule_makespan(this->AsFFI());
    return result;
}

inline int64_t campion::project_scheduling::SgsSchedule::lower_bound() const {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_SgsSchedule_lower_bound(this->AsFFI());
    return result;
}

inline const campion::project_scheduling::capi::SgsSchedule* campion::project_scheduling::SgsSchedule::AsFFI() const {
    return reinterpret_cast<const campion::project_scheduling::capi::SgsSchedule*>(this);
}

inline campion::project_scheduling::capi::SgsSchedule* campion::project_scheduling::SgsSchedule::AsFFI() {
    return reinterpret_cast<campion::project_scheduling::capi::SgsSchedule*>(this);
}

inline const campion::project_scheduling::SgsSchedule* campion::project_scheduling::SgsSchedule::FromFFI(const campion::project_scheduling::capi::SgsSchedule* ptr) {
    return reinterpret_cast<const campion::project_scheduling::SgsSchedule*>(ptr);
}

inline campion::project_scheduling::SgsSchedule* campion::project_scheduling::SgsSchedule::FromFFI(campion::project_scheduling::capi::SgsSchedule* ptr) {
    return reinterpret_cast<campion::project_scheduling::SgsSchedule*>(ptr);
}

inline void campion::project_scheduling::SgsSchedule::operator delete(void* ptr) {
    campion::project_scheduling::capi::campion_project_scheduling_SgsSchedule_destroy(reinterpret_cast<campion::project_scheduling::capi::SgsSchedule*>(ptr));
}


#endif // CAMPION_project_scheduling_SgsSchedule_HPP
