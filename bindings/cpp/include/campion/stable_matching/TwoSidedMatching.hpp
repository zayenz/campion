#ifndef CAMPION_stable_matching_TwoSidedMatching_HPP
#define CAMPION_stable_matching_TwoSidedMatching_HPP

#include "TwoSidedMatching.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::stable_matching {
namespace capi {
    extern "C" {

    campion::diplomat::capi::DiplomatI64View campion_stable_matching_TwoSidedMatching_receivers(const campion::stable_matching::capi::TwoSidedMatching* self);

    void campion_stable_matching_TwoSidedMatching_destroy(TwoSidedMatching* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const int64_t> campion::stable_matching::TwoSidedMatching::receivers() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::stable_matching::capi::campion_stable_matching_TwoSidedMatching_receivers(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline const campion::stable_matching::capi::TwoSidedMatching* campion::stable_matching::TwoSidedMatching::AsFFI() const {
    return reinterpret_cast<const campion::stable_matching::capi::TwoSidedMatching*>(this);
}

inline campion::stable_matching::capi::TwoSidedMatching* campion::stable_matching::TwoSidedMatching::AsFFI() {
    return reinterpret_cast<campion::stable_matching::capi::TwoSidedMatching*>(this);
}

inline const campion::stable_matching::TwoSidedMatching* campion::stable_matching::TwoSidedMatching::FromFFI(const campion::stable_matching::capi::TwoSidedMatching* ptr) {
    return reinterpret_cast<const campion::stable_matching::TwoSidedMatching*>(ptr);
}

inline campion::stable_matching::TwoSidedMatching* campion::stable_matching::TwoSidedMatching::FromFFI(campion::stable_matching::capi::TwoSidedMatching* ptr) {
    return reinterpret_cast<campion::stable_matching::TwoSidedMatching*>(ptr);
}

inline void campion::stable_matching::TwoSidedMatching::operator delete(void* ptr) {
    campion::stable_matching::capi::campion_stable_matching_TwoSidedMatching_destroy(reinterpret_cast<campion::stable_matching::capi::TwoSidedMatching*>(ptr));
}


#endif // CAMPION_stable_matching_TwoSidedMatching_HPP
