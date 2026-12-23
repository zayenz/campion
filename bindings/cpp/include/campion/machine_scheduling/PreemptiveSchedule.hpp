#ifndef CAMPION_machine_scheduling_PreemptiveSchedule_HPP
#define CAMPION_machine_scheduling_PreemptiveSchedule_HPP

#include "PreemptiveSchedule.d.hpp"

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

    const campion::machine_scheduling::capi::Schedule* campion_machine_scheduling_PreemptiveSchedule_schedule(const campion::machine_scheduling::capi::PreemptiveSchedule* self);

    int64_t campion_machine_scheduling_PreemptiveSchedule_value(const campion::machine_scheduling::capi::PreemptiveSchedule* self);

    campion::diplomat::capi::DiplomatUsizeView campion_machine_scheduling_PreemptiveSchedule_witness(const campion::machine_scheduling::capi::PreemptiveSchedule* self);

    void campion_machine_scheduling_PreemptiveSchedule_destroy(PreemptiveSchedule* self);

    } // extern "C"
} // namespace capi
} // namespace

inline const campion::machine_scheduling::Schedule& campion::machine_scheduling::PreemptiveSchedule::schedule() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_PreemptiveSchedule_schedule(this->AsFFI());
    return *campion::machine_scheduling::Schedule::FromFFI(result);
}

inline int64_t campion::machine_scheduling::PreemptiveSchedule::value() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_PreemptiveSchedule_value(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const size_t> campion::machine_scheduling::PreemptiveSchedule::witness() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_PreemptiveSchedule_witness(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline const campion::machine_scheduling::capi::PreemptiveSchedule* campion::machine_scheduling::PreemptiveSchedule::AsFFI() const {
    return reinterpret_cast<const campion::machine_scheduling::capi::PreemptiveSchedule*>(this);
}

inline campion::machine_scheduling::capi::PreemptiveSchedule* campion::machine_scheduling::PreemptiveSchedule::AsFFI() {
    return reinterpret_cast<campion::machine_scheduling::capi::PreemptiveSchedule*>(this);
}

inline const campion::machine_scheduling::PreemptiveSchedule* campion::machine_scheduling::PreemptiveSchedule::FromFFI(const campion::machine_scheduling::capi::PreemptiveSchedule* ptr) {
    return reinterpret_cast<const campion::machine_scheduling::PreemptiveSchedule*>(ptr);
}

inline campion::machine_scheduling::PreemptiveSchedule* campion::machine_scheduling::PreemptiveSchedule::FromFFI(campion::machine_scheduling::capi::PreemptiveSchedule* ptr) {
    return reinterpret_cast<campion::machine_scheduling::PreemptiveSchedule*>(ptr);
}

inline void campion::machine_scheduling::PreemptiveSchedule::operator delete(void* ptr) {
    campion::machine_scheduling::capi::campion_machine_scheduling_PreemptiveSchedule_destroy(reinterpret_cast<campion::machine_scheduling::capi::PreemptiveSchedule*>(ptr));
}


#endif // CAMPION_machine_scheduling_PreemptiveSchedule_HPP
