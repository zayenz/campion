#ifndef CAMPION_machine_scheduling_Schedule_HPP
#define CAMPION_machine_scheduling_Schedule_HPP

#include "Schedule.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::machine_scheduling {
namespace capi {
    extern "C" {

    campion::diplomat::capi::DiplomatUsizeView campion_machine_scheduling_Schedule_jobs(const campion::machine_scheduling::capi::Schedule* self);

    campion::diplomat::capi::DiplomatUsizeView campion_machine_scheduling_Schedule_machines(const campion::machine_scheduling::capi::Schedule* self);

    campion::diplomat::capi::DiplomatI64View campion_machine_scheduling_Schedule_starts(const campion::machine_scheduling::capi::Schedule* self);

    campion::diplomat::capi::DiplomatI64View campion_machine_scheduling_Schedule_ends(const campion::machine_scheduling::capi::Schedule* self);

    void campion_machine_scheduling_Schedule_destroy(Schedule* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const size_t> campion::machine_scheduling::Schedule::jobs() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_Schedule_jobs(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline campion::diplomat::span<const size_t> campion::machine_scheduling::Schedule::machines() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_Schedule_machines(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::machine_scheduling::Schedule::starts() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_Schedule_starts(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::machine_scheduling::Schedule::ends() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_Schedule_ends(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline const campion::machine_scheduling::capi::Schedule* campion::machine_scheduling::Schedule::AsFFI() const {
    return reinterpret_cast<const campion::machine_scheduling::capi::Schedule*>(this);
}

inline campion::machine_scheduling::capi::Schedule* campion::machine_scheduling::Schedule::AsFFI() {
    return reinterpret_cast<campion::machine_scheduling::capi::Schedule*>(this);
}

inline const campion::machine_scheduling::Schedule* campion::machine_scheduling::Schedule::FromFFI(const campion::machine_scheduling::capi::Schedule* ptr) {
    return reinterpret_cast<const campion::machine_scheduling::Schedule*>(ptr);
}

inline campion::machine_scheduling::Schedule* campion::machine_scheduling::Schedule::FromFFI(campion::machine_scheduling::capi::Schedule* ptr) {
    return reinterpret_cast<campion::machine_scheduling::Schedule*>(ptr);
}

inline void campion::machine_scheduling::Schedule::operator delete(void* ptr) {
    campion::machine_scheduling::capi::campion_machine_scheduling_Schedule_destroy(reinterpret_cast<campion::machine_scheduling::capi::Schedule*>(ptr));
}


#endif // CAMPION_machine_scheduling_Schedule_HPP
