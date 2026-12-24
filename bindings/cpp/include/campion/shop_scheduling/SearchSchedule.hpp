#ifndef CAMPION_shop_scheduling_SearchSchedule_HPP
#define CAMPION_shop_scheduling_SearchSchedule_HPP

#include "SearchSchedule.d.hpp"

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


namespace campion::shop_scheduling {
namespace capi {
    extern "C" {

    campion::shop_scheduling::capi::Status campion_shop_scheduling_SearchSchedule_status(const campion::shop_scheduling::capi::SearchSchedule* self);

    const campion::shop_scheduling::capi::Schedule* campion_shop_scheduling_SearchSchedule_schedule(const campion::shop_scheduling::capi::SearchSchedule* self);

    int64_t campion_shop_scheduling_SearchSchedule_lower_bound(const campion::shop_scheduling::capi::SearchSchedule* self);

    campion::shop_scheduling::capi::Statistics campion_shop_scheduling_SearchSchedule_statistics(const campion::shop_scheduling::capi::SearchSchedule* self);

    void campion_shop_scheduling_SearchSchedule_destroy(SearchSchedule* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::shop_scheduling::Status campion::shop_scheduling::SearchSchedule::status() const {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_SearchSchedule_status(this->AsFFI());
    return campion::shop_scheduling::Status::FromFFI(result);
}

inline const campion::shop_scheduling::Schedule& campion::shop_scheduling::SearchSchedule::schedule() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_SearchSchedule_schedule(this->AsFFI());
    return *campion::shop_scheduling::Schedule::FromFFI(result);
}

inline int64_t campion::shop_scheduling::SearchSchedule::lower_bound() const {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_SearchSchedule_lower_bound(this->AsFFI());
    return result;
}

inline campion::shop_scheduling::Statistics campion::shop_scheduling::SearchSchedule::statistics() const {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_SearchSchedule_statistics(this->AsFFI());
    return campion::shop_scheduling::Statistics::FromFFI(result);
}

inline const campion::shop_scheduling::capi::SearchSchedule* campion::shop_scheduling::SearchSchedule::AsFFI() const {
    return reinterpret_cast<const campion::shop_scheduling::capi::SearchSchedule*>(this);
}

inline campion::shop_scheduling::capi::SearchSchedule* campion::shop_scheduling::SearchSchedule::AsFFI() {
    return reinterpret_cast<campion::shop_scheduling::capi::SearchSchedule*>(this);
}

inline const campion::shop_scheduling::SearchSchedule* campion::shop_scheduling::SearchSchedule::FromFFI(const campion::shop_scheduling::capi::SearchSchedule* ptr) {
    return reinterpret_cast<const campion::shop_scheduling::SearchSchedule*>(ptr);
}

inline campion::shop_scheduling::SearchSchedule* campion::shop_scheduling::SearchSchedule::FromFFI(campion::shop_scheduling::capi::SearchSchedule* ptr) {
    return reinterpret_cast<campion::shop_scheduling::SearchSchedule*>(ptr);
}

inline void campion::shop_scheduling::SearchSchedule::operator delete(void* ptr) {
    campion::shop_scheduling::capi::campion_shop_scheduling_SearchSchedule_destroy(reinterpret_cast<campion::shop_scheduling::capi::SearchSchedule*>(ptr));
}


#endif // CAMPION_shop_scheduling_SearchSchedule_HPP
