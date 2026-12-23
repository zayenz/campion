#ifndef CAMPION_machine_scheduling_CarlierSchedule_HPP
#define CAMPION_machine_scheduling_CarlierSchedule_HPP

#include "CarlierSchedule.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Schedule.hpp"
#include "Statistics.hpp"
#include "Status.hpp"


namespace campion::machine_scheduling {
namespace capi {
    extern "C" {

    campion::machine_scheduling::capi::Status campion_machine_scheduling_CarlierSchedule_status(const campion::machine_scheduling::capi::CarlierSchedule* self);

    const campion::machine_scheduling::capi::Schedule* campion_machine_scheduling_CarlierSchedule_schedule(const campion::machine_scheduling::capi::CarlierSchedule* self);

    int64_t campion_machine_scheduling_CarlierSchedule_value(const campion::machine_scheduling::capi::CarlierSchedule* self);

    int64_t campion_machine_scheduling_CarlierSchedule_lower_bound(const campion::machine_scheduling::capi::CarlierSchedule* self);

    campion::machine_scheduling::capi::Statistics campion_machine_scheduling_CarlierSchedule_statistics(const campion::machine_scheduling::capi::CarlierSchedule* self);

    void campion_machine_scheduling_CarlierSchedule_destroy(CarlierSchedule* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::machine_scheduling::Status campion::machine_scheduling::CarlierSchedule::status() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_CarlierSchedule_status(this->AsFFI());
    return campion::machine_scheduling::Status::FromFFI(result);
}

inline const campion::machine_scheduling::Schedule& campion::machine_scheduling::CarlierSchedule::schedule() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_CarlierSchedule_schedule(this->AsFFI());
    return *campion::machine_scheduling::Schedule::FromFFI(result);
}

inline int64_t campion::machine_scheduling::CarlierSchedule::value() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_CarlierSchedule_value(this->AsFFI());
    return result;
}

inline int64_t campion::machine_scheduling::CarlierSchedule::lower_bound() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_CarlierSchedule_lower_bound(this->AsFFI());
    return result;
}

inline campion::machine_scheduling::Statistics campion::machine_scheduling::CarlierSchedule::statistics() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_CarlierSchedule_statistics(this->AsFFI());
    return campion::machine_scheduling::Statistics::FromFFI(result);
}

inline const campion::machine_scheduling::capi::CarlierSchedule* campion::machine_scheduling::CarlierSchedule::AsFFI() const {
    return reinterpret_cast<const campion::machine_scheduling::capi::CarlierSchedule*>(this);
}

inline campion::machine_scheduling::capi::CarlierSchedule* campion::machine_scheduling::CarlierSchedule::AsFFI() {
    return reinterpret_cast<campion::machine_scheduling::capi::CarlierSchedule*>(this);
}

inline const campion::machine_scheduling::CarlierSchedule* campion::machine_scheduling::CarlierSchedule::FromFFI(const campion::machine_scheduling::capi::CarlierSchedule* ptr) {
    return reinterpret_cast<const campion::machine_scheduling::CarlierSchedule*>(ptr);
}

inline campion::machine_scheduling::CarlierSchedule* campion::machine_scheduling::CarlierSchedule::FromFFI(campion::machine_scheduling::capi::CarlierSchedule* ptr) {
    return reinterpret_cast<campion::machine_scheduling::CarlierSchedule*>(ptr);
}

inline void campion::machine_scheduling::CarlierSchedule::operator delete(void* ptr) {
    campion::machine_scheduling::capi::campion_machine_scheduling_CarlierSchedule_destroy(reinterpret_cast<campion::machine_scheduling::capi::CarlierSchedule*>(ptr));
}


#endif // CAMPION_machine_scheduling_CarlierSchedule_HPP
