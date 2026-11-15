#ifndef CAMPION_stable_matching_TwoSided_HPP
#define CAMPION_stable_matching_TwoSided_HPP

#include "TwoSided.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "ReadError.hpp"


namespace campion::stable_matching {
namespace capi {
    extern "C" {

    typedef struct campion_stable_matching_TwoSided_read_result {union {campion::stable_matching::capi::TwoSided* ok; campion::stable_matching::capi::ReadError err;}; bool is_ok;} campion_stable_matching_TwoSided_read_result;
    campion_stable_matching_TwoSided_read_result campion_stable_matching_TwoSided_read(campion::diplomat::capi::DiplomatU8View input);

    uint32_t campion_stable_matching_TwoSided_proposer_count(const campion::stable_matching::capi::TwoSided* self);

    uint32_t campion_stable_matching_TwoSided_receiver_count(const campion::stable_matching::capi::TwoSided* self);

    void campion_stable_matching_TwoSided_destroy(TwoSided* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::result<std::unique_ptr<campion::stable_matching::TwoSided>, campion::stable_matching::ReadError> campion::stable_matching::TwoSided::read(campion::diplomat::span<const uint8_t> input) {
    auto result = campion::stable_matching::capi::campion_stable_matching_TwoSided_read({input.data(), input.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::stable_matching::TwoSided>, campion::stable_matching::ReadError>(campion::diplomat::Ok<std::unique_ptr<campion::stable_matching::TwoSided>>(std::unique_ptr<campion::stable_matching::TwoSided>(campion::stable_matching::TwoSided::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::stable_matching::TwoSided>, campion::stable_matching::ReadError>(campion::diplomat::Err<campion::stable_matching::ReadError>(campion::stable_matching::ReadError::FromFFI(result.err)));
}

inline uint32_t campion::stable_matching::TwoSided::proposer_count() const {
    auto result = campion::stable_matching::capi::campion_stable_matching_TwoSided_proposer_count(this->AsFFI());
    return result;
}

inline uint32_t campion::stable_matching::TwoSided::receiver_count() const {
    auto result = campion::stable_matching::capi::campion_stable_matching_TwoSided_receiver_count(this->AsFFI());
    return result;
}

inline const campion::stable_matching::capi::TwoSided* campion::stable_matching::TwoSided::AsFFI() const {
    return reinterpret_cast<const campion::stable_matching::capi::TwoSided*>(this);
}

inline campion::stable_matching::capi::TwoSided* campion::stable_matching::TwoSided::AsFFI() {
    return reinterpret_cast<campion::stable_matching::capi::TwoSided*>(this);
}

inline const campion::stable_matching::TwoSided* campion::stable_matching::TwoSided::FromFFI(const campion::stable_matching::capi::TwoSided* ptr) {
    return reinterpret_cast<const campion::stable_matching::TwoSided*>(ptr);
}

inline campion::stable_matching::TwoSided* campion::stable_matching::TwoSided::FromFFI(campion::stable_matching::capi::TwoSided* ptr) {
    return reinterpret_cast<campion::stable_matching::TwoSided*>(ptr);
}

inline void campion::stable_matching::TwoSided::operator delete(void* ptr) {
    campion::stable_matching::capi::campion_stable_matching_TwoSided_destroy(reinterpret_cast<campion::stable_matching::capi::TwoSided*>(ptr));
}


#endif // CAMPION_stable_matching_TwoSided_HPP
