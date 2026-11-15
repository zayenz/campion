#ifndef CAMPION_stable_matching_TwoSidedBuilder_HPP
#define CAMPION_stable_matching_TwoSidedBuilder_HPP

#include "TwoSidedBuilder.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "ModelError.hpp"
#include "TwoSided.hpp"


namespace campion::stable_matching {
namespace capi {
    extern "C" {

    campion::stable_matching::capi::TwoSidedBuilder* campion_stable_matching_TwoSidedBuilder_create(void);

    uint32_t campion_stable_matching_TwoSidedBuilder_add_proposer(campion::stable_matching::capi::TwoSidedBuilder* self, campion::diplomat::capi::DiplomatU32View receivers);

    uint32_t campion_stable_matching_TwoSidedBuilder_add_weighted_proposer(campion::stable_matching::capi::TwoSidedBuilder* self, campion::diplomat::capi::DiplomatU32View receivers, campion::diplomat::capi::DiplomatI64View weights);

    uint32_t campion_stable_matching_TwoSidedBuilder_add_receiver(campion::stable_matching::capi::TwoSidedBuilder* self, campion::diplomat::capi::DiplomatU32View proposers, uint32_t capacity);

    typedef struct campion_stable_matching_TwoSidedBuilder_build_result {union {campion::stable_matching::capi::TwoSided* ok; campion::stable_matching::capi::ModelError err;}; bool is_ok;} campion_stable_matching_TwoSidedBuilder_build_result;
    campion_stable_matching_TwoSidedBuilder_build_result campion_stable_matching_TwoSidedBuilder_build(campion::stable_matching::capi::TwoSidedBuilder* self);

    void campion_stable_matching_TwoSidedBuilder_destroy(TwoSidedBuilder* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::stable_matching::TwoSidedBuilder> campion::stable_matching::TwoSidedBuilder::create() {
    auto result = campion::stable_matching::capi::campion_stable_matching_TwoSidedBuilder_create();
    return std::unique_ptr<campion::stable_matching::TwoSidedBuilder>(campion::stable_matching::TwoSidedBuilder::FromFFI(result));
}

inline uint32_t campion::stable_matching::TwoSidedBuilder::add_proposer(campion::diplomat::span<const uint32_t> receivers) {
    auto result = campion::stable_matching::capi::campion_stable_matching_TwoSidedBuilder_add_proposer(this->AsFFI(),
        {receivers.data(), receivers.size()});
    return result;
}

inline uint32_t campion::stable_matching::TwoSidedBuilder::add_weighted_proposer(campion::diplomat::span<const uint32_t> receivers, campion::diplomat::span<const int64_t> weights) {
    auto result = campion::stable_matching::capi::campion_stable_matching_TwoSidedBuilder_add_weighted_proposer(this->AsFFI(),
        {receivers.data(), receivers.size()},
        {weights.data(), weights.size()});
    return result;
}

inline uint32_t campion::stable_matching::TwoSidedBuilder::add_receiver(campion::diplomat::span<const uint32_t> proposers, uint32_t capacity) {
    auto result = campion::stable_matching::capi::campion_stable_matching_TwoSidedBuilder_add_receiver(this->AsFFI(),
        {proposers.data(), proposers.size()},
        capacity);
    return result;
}

inline campion::diplomat::result<std::unique_ptr<campion::stable_matching::TwoSided>, campion::stable_matching::ModelError> campion::stable_matching::TwoSidedBuilder::build() {
    auto result = campion::stable_matching::capi::campion_stable_matching_TwoSidedBuilder_build(this->AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::stable_matching::TwoSided>, campion::stable_matching::ModelError>(campion::diplomat::Ok<std::unique_ptr<campion::stable_matching::TwoSided>>(std::unique_ptr<campion::stable_matching::TwoSided>(campion::stable_matching::TwoSided::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::stable_matching::TwoSided>, campion::stable_matching::ModelError>(campion::diplomat::Err<campion::stable_matching::ModelError>(campion::stable_matching::ModelError::FromFFI(result.err)));
}

inline const campion::stable_matching::capi::TwoSidedBuilder* campion::stable_matching::TwoSidedBuilder::AsFFI() const {
    return reinterpret_cast<const campion::stable_matching::capi::TwoSidedBuilder*>(this);
}

inline campion::stable_matching::capi::TwoSidedBuilder* campion::stable_matching::TwoSidedBuilder::AsFFI() {
    return reinterpret_cast<campion::stable_matching::capi::TwoSidedBuilder*>(this);
}

inline const campion::stable_matching::TwoSidedBuilder* campion::stable_matching::TwoSidedBuilder::FromFFI(const campion::stable_matching::capi::TwoSidedBuilder* ptr) {
    return reinterpret_cast<const campion::stable_matching::TwoSidedBuilder*>(ptr);
}

inline campion::stable_matching::TwoSidedBuilder* campion::stable_matching::TwoSidedBuilder::FromFFI(campion::stable_matching::capi::TwoSidedBuilder* ptr) {
    return reinterpret_cast<campion::stable_matching::TwoSidedBuilder*>(ptr);
}

inline void campion::stable_matching::TwoSidedBuilder::operator delete(void* ptr) {
    campion::stable_matching::capi::campion_stable_matching_TwoSidedBuilder_destroy(reinterpret_cast<campion::stable_matching::capi::TwoSidedBuilder*>(ptr));
}


#endif // CAMPION_stable_matching_TwoSidedBuilder_HPP
