#ifndef CAMPION_machine_scheduling_Approximation_HPP
#define CAMPION_machine_scheduling_Approximation_HPP

#include "Approximation.d.hpp"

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

    const campion::machine_scheduling::capi::Schedule* campion_machine_scheduling_Approximation_schedule(const campion::machine_scheduling::capi::Approximation* self);

    int64_t campion_machine_scheduling_Approximation_value(const campion::machine_scheduling::capi::Approximation* self);

    int64_t campion_machine_scheduling_Approximation_lower_bound(const campion::machine_scheduling::capi::Approximation* self);

    void campion_machine_scheduling_Approximation_destroy(Approximation* self);

    } // extern "C"
} // namespace capi
} // namespace

inline const campion::machine_scheduling::Schedule& campion::machine_scheduling::Approximation::schedule() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_Approximation_schedule(this->AsFFI());
    return *campion::machine_scheduling::Schedule::FromFFI(result);
}

inline int64_t campion::machine_scheduling::Approximation::value() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_Approximation_value(this->AsFFI());
    return result;
}

inline int64_t campion::machine_scheduling::Approximation::lower_bound() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_Approximation_lower_bound(this->AsFFI());
    return result;
}

inline const campion::machine_scheduling::capi::Approximation* campion::machine_scheduling::Approximation::AsFFI() const {
    return reinterpret_cast<const campion::machine_scheduling::capi::Approximation*>(this);
}

inline campion::machine_scheduling::capi::Approximation* campion::machine_scheduling::Approximation::AsFFI() {
    return reinterpret_cast<campion::machine_scheduling::capi::Approximation*>(this);
}

inline const campion::machine_scheduling::Approximation* campion::machine_scheduling::Approximation::FromFFI(const campion::machine_scheduling::capi::Approximation* ptr) {
    return reinterpret_cast<const campion::machine_scheduling::Approximation*>(ptr);
}

inline campion::machine_scheduling::Approximation* campion::machine_scheduling::Approximation::FromFFI(campion::machine_scheduling::capi::Approximation* ptr) {
    return reinterpret_cast<campion::machine_scheduling::Approximation*>(ptr);
}

inline void campion::machine_scheduling::Approximation::operator delete(void* ptr) {
    campion::machine_scheduling::capi::campion_machine_scheduling_Approximation_destroy(reinterpret_cast<campion::machine_scheduling::capi::Approximation*>(ptr));
}


#endif // CAMPION_machine_scheduling_Approximation_HPP
