#ifndef CAMPION_stable_matching_OptimalMatching_HPP
#define CAMPION_stable_matching_OptimalMatching_HPP

#include "OptimalMatching.d.hpp"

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

    campion::diplomat::capi::DiplomatI64View campion_stable_matching_OptimalMatching_receivers(const campion::stable_matching::capi::OptimalMatching* self);

    int64_t campion_stable_matching_OptimalMatching_cost(const campion::stable_matching::capi::OptimalMatching* self);

    void campion_stable_matching_OptimalMatching_destroy(OptimalMatching* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const int64_t> campion::stable_matching::OptimalMatching::receivers() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::stable_matching::capi::campion_stable_matching_OptimalMatching_receivers(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline int64_t campion::stable_matching::OptimalMatching::cost() const {
    auto result = campion::stable_matching::capi::campion_stable_matching_OptimalMatching_cost(this->AsFFI());
    return result;
}

inline const campion::stable_matching::capi::OptimalMatching* campion::stable_matching::OptimalMatching::AsFFI() const {
    return reinterpret_cast<const campion::stable_matching::capi::OptimalMatching*>(this);
}

inline campion::stable_matching::capi::OptimalMatching* campion::stable_matching::OptimalMatching::AsFFI() {
    return reinterpret_cast<campion::stable_matching::capi::OptimalMatching*>(this);
}

inline const campion::stable_matching::OptimalMatching* campion::stable_matching::OptimalMatching::FromFFI(const campion::stable_matching::capi::OptimalMatching* ptr) {
    return reinterpret_cast<const campion::stable_matching::OptimalMatching*>(ptr);
}

inline campion::stable_matching::OptimalMatching* campion::stable_matching::OptimalMatching::FromFFI(campion::stable_matching::capi::OptimalMatching* ptr) {
    return reinterpret_cast<campion::stable_matching::OptimalMatching*>(ptr);
}

inline void campion::stable_matching::OptimalMatching::operator delete(void* ptr) {
    campion::stable_matching::capi::campion_stable_matching_OptimalMatching_destroy(reinterpret_cast<campion::stable_matching::capi::OptimalMatching*>(ptr));
}


#endif // CAMPION_stable_matching_OptimalMatching_HPP
