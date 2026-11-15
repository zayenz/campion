#ifndef CAMPION_stable_matching_RoommatesOutcome_HPP
#define CAMPION_stable_matching_RoommatesOutcome_HPP

#include "RoommatesOutcome.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "RoommatesStatus.hpp"


namespace campion::stable_matching {
namespace capi {
    extern "C" {

    campion::stable_matching::capi::RoommatesStatus campion_stable_matching_RoommatesOutcome_status(const campion::stable_matching::capi::RoommatesOutcome* self);

    campion::diplomat::capi::DiplomatI64View campion_stable_matching_RoommatesOutcome_roommates(const campion::stable_matching::capi::RoommatesOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_stable_matching_RoommatesOutcome_party_agents(const campion::stable_matching::capi::RoommatesOutcome* self);

    campion::diplomat::capi::DiplomatUsizeView campion_stable_matching_RoommatesOutcome_party_offsets(const campion::stable_matching::capi::RoommatesOutcome* self);

    void campion_stable_matching_RoommatesOutcome_destroy(RoommatesOutcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::stable_matching::RoommatesStatus campion::stable_matching::RoommatesOutcome::status() const {
    auto result = campion::stable_matching::capi::campion_stable_matching_RoommatesOutcome_status(this->AsFFI());
    return campion::stable_matching::RoommatesStatus::FromFFI(result);
}

inline campion::diplomat::span<const int64_t> campion::stable_matching::RoommatesOutcome::roommates() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::stable_matching::capi::campion_stable_matching_RoommatesOutcome_roommates(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::stable_matching::RoommatesOutcome::party_agents() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::stable_matching::capi::campion_stable_matching_RoommatesOutcome_party_agents(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const size_t> campion::stable_matching::RoommatesOutcome::party_offsets() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::stable_matching::capi::campion_stable_matching_RoommatesOutcome_party_offsets(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline const campion::stable_matching::capi::RoommatesOutcome* campion::stable_matching::RoommatesOutcome::AsFFI() const {
    return reinterpret_cast<const campion::stable_matching::capi::RoommatesOutcome*>(this);
}

inline campion::stable_matching::capi::RoommatesOutcome* campion::stable_matching::RoommatesOutcome::AsFFI() {
    return reinterpret_cast<campion::stable_matching::capi::RoommatesOutcome*>(this);
}

inline const campion::stable_matching::RoommatesOutcome* campion::stable_matching::RoommatesOutcome::FromFFI(const campion::stable_matching::capi::RoommatesOutcome* ptr) {
    return reinterpret_cast<const campion::stable_matching::RoommatesOutcome*>(ptr);
}

inline campion::stable_matching::RoommatesOutcome* campion::stable_matching::RoommatesOutcome::FromFFI(campion::stable_matching::capi::RoommatesOutcome* ptr) {
    return reinterpret_cast<campion::stable_matching::RoommatesOutcome*>(ptr);
}

inline void campion::stable_matching::RoommatesOutcome::operator delete(void* ptr) {
    campion::stable_matching::capi::campion_stable_matching_RoommatesOutcome_destroy(reinterpret_cast<campion::stable_matching::capi::RoommatesOutcome*>(ptr));
}


#endif // CAMPION_stable_matching_RoommatesOutcome_HPP
