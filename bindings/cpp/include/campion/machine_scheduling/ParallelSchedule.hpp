#ifndef CAMPION_machine_scheduling_ParallelSchedule_HPP
#define CAMPION_machine_scheduling_ParallelSchedule_HPP

#include "ParallelSchedule.d.hpp"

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


namespace campion::machine_scheduling {
namespace capi {
    extern "C" {

    const campion::machine_scheduling::capi::Schedule* campion_machine_scheduling_ParallelSchedule_schedule(const campion::machine_scheduling::capi::ParallelSchedule* self);

    int64_t campion_machine_scheduling_ParallelSchedule_value(const campion::machine_scheduling::capi::ParallelSchedule* self);

    void campion_machine_scheduling_ParallelSchedule_destroy(ParallelSchedule* self);

    } // extern "C"
} // namespace capi
} // namespace

inline const campion::machine_scheduling::Schedule& campion::machine_scheduling::ParallelSchedule::schedule() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_ParallelSchedule_schedule(this->AsFFI());
    return *campion::machine_scheduling::Schedule::FromFFI(result);
}

inline int64_t campion::machine_scheduling::ParallelSchedule::value() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_ParallelSchedule_value(this->AsFFI());
    return result;
}

inline const campion::machine_scheduling::capi::ParallelSchedule* campion::machine_scheduling::ParallelSchedule::AsFFI() const {
    return reinterpret_cast<const campion::machine_scheduling::capi::ParallelSchedule*>(this);
}

inline campion::machine_scheduling::capi::ParallelSchedule* campion::machine_scheduling::ParallelSchedule::AsFFI() {
    return reinterpret_cast<campion::machine_scheduling::capi::ParallelSchedule*>(this);
}

inline const campion::machine_scheduling::ParallelSchedule* campion::machine_scheduling::ParallelSchedule::FromFFI(const campion::machine_scheduling::capi::ParallelSchedule* ptr) {
    return reinterpret_cast<const campion::machine_scheduling::ParallelSchedule*>(ptr);
}

inline campion::machine_scheduling::ParallelSchedule* campion::machine_scheduling::ParallelSchedule::FromFFI(campion::machine_scheduling::capi::ParallelSchedule* ptr) {
    return reinterpret_cast<campion::machine_scheduling::ParallelSchedule*>(ptr);
}

inline void campion::machine_scheduling::ParallelSchedule::operator delete(void* ptr) {
    campion::machine_scheduling::capi::campion_machine_scheduling_ParallelSchedule_destroy(reinterpret_cast<campion::machine_scheduling::capi::ParallelSchedule*>(ptr));
}


#endif // CAMPION_machine_scheduling_ParallelSchedule_HPP
