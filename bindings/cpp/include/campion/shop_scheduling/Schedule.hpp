#ifndef CAMPION_shop_scheduling_Schedule_HPP
#define CAMPION_shop_scheduling_Schedule_HPP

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


namespace campion::shop_scheduling {
namespace capi {
    extern "C" {

    campion::diplomat::capi::DiplomatUsizeView campion_shop_scheduling_Schedule_machine_orders(const campion::shop_scheduling::capi::Schedule* self);

    campion::diplomat::capi::DiplomatUsizeView campion_shop_scheduling_Schedule_machine_offsets(const campion::shop_scheduling::capi::Schedule* self);

    campion::diplomat::capi::DiplomatI64View campion_shop_scheduling_Schedule_starts(const campion::shop_scheduling::capi::Schedule* self);

    int64_t campion_shop_scheduling_Schedule_makespan(const campion::shop_scheduling::capi::Schedule* self);

    void campion_shop_scheduling_Schedule_destroy(Schedule* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const size_t> campion::shop_scheduling::Schedule::machine_orders() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_Schedule_machine_orders(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline campion::diplomat::span<const size_t> campion::shop_scheduling::Schedule::machine_offsets() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_Schedule_machine_offsets(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::shop_scheduling::Schedule::starts() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_Schedule_starts(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline int64_t campion::shop_scheduling::Schedule::makespan() const {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_Schedule_makespan(this->AsFFI());
    return result;
}

inline const campion::shop_scheduling::capi::Schedule* campion::shop_scheduling::Schedule::AsFFI() const {
    return reinterpret_cast<const campion::shop_scheduling::capi::Schedule*>(this);
}

inline campion::shop_scheduling::capi::Schedule* campion::shop_scheduling::Schedule::AsFFI() {
    return reinterpret_cast<campion::shop_scheduling::capi::Schedule*>(this);
}

inline const campion::shop_scheduling::Schedule* campion::shop_scheduling::Schedule::FromFFI(const campion::shop_scheduling::capi::Schedule* ptr) {
    return reinterpret_cast<const campion::shop_scheduling::Schedule*>(ptr);
}

inline campion::shop_scheduling::Schedule* campion::shop_scheduling::Schedule::FromFFI(campion::shop_scheduling::capi::Schedule* ptr) {
    return reinterpret_cast<campion::shop_scheduling::Schedule*>(ptr);
}

inline void campion::shop_scheduling::Schedule::operator delete(void* ptr) {
    campion::shop_scheduling::capi::campion_shop_scheduling_Schedule_destroy(reinterpret_cast<campion::shop_scheduling::capi::Schedule*>(ptr));
}


#endif // CAMPION_shop_scheduling_Schedule_HPP
