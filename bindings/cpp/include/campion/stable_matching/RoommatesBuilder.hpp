#ifndef CAMPION_stable_matching_RoommatesBuilder_HPP
#define CAMPION_stable_matching_RoommatesBuilder_HPP

#include "RoommatesBuilder.d.hpp"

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
#include "Roommates.hpp"


namespace campion::stable_matching {
namespace capi {
    extern "C" {

    campion::stable_matching::capi::RoommatesBuilder* campion_stable_matching_RoommatesBuilder_create(void);

    uint32_t campion_stable_matching_RoommatesBuilder_add_agent(campion::stable_matching::capi::RoommatesBuilder* self, campion::diplomat::capi::DiplomatU32View agents);

    uint32_t campion_stable_matching_RoommatesBuilder_add_weighted_agent(campion::stable_matching::capi::RoommatesBuilder* self, campion::diplomat::capi::DiplomatU32View agents, campion::diplomat::capi::DiplomatI64View weights);

    typedef struct campion_stable_matching_RoommatesBuilder_build_result {union {campion::stable_matching::capi::Roommates* ok; campion::stable_matching::capi::ModelError err;}; bool is_ok;} campion_stable_matching_RoommatesBuilder_build_result;
    campion_stable_matching_RoommatesBuilder_build_result campion_stable_matching_RoommatesBuilder_build(campion::stable_matching::capi::RoommatesBuilder* self);

    void campion_stable_matching_RoommatesBuilder_destroy(RoommatesBuilder* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::stable_matching::RoommatesBuilder> campion::stable_matching::RoommatesBuilder::create() {
    auto result = campion::stable_matching::capi::campion_stable_matching_RoommatesBuilder_create();
    return std::unique_ptr<campion::stable_matching::RoommatesBuilder>(campion::stable_matching::RoommatesBuilder::FromFFI(result));
}

inline uint32_t campion::stable_matching::RoommatesBuilder::add_agent(campion::diplomat::span<const uint32_t> agents) {
    auto result = campion::stable_matching::capi::campion_stable_matching_RoommatesBuilder_add_agent(this->AsFFI(),
        {agents.data(), agents.size()});
    return result;
}

inline uint32_t campion::stable_matching::RoommatesBuilder::add_weighted_agent(campion::diplomat::span<const uint32_t> agents, campion::diplomat::span<const int64_t> weights) {
    auto result = campion::stable_matching::capi::campion_stable_matching_RoommatesBuilder_add_weighted_agent(this->AsFFI(),
        {agents.data(), agents.size()},
        {weights.data(), weights.size()});
    return result;
}

inline campion::diplomat::result<std::unique_ptr<campion::stable_matching::Roommates>, campion::stable_matching::ModelError> campion::stable_matching::RoommatesBuilder::build() {
    auto result = campion::stable_matching::capi::campion_stable_matching_RoommatesBuilder_build(this->AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::stable_matching::Roommates>, campion::stable_matching::ModelError>(campion::diplomat::Ok<std::unique_ptr<campion::stable_matching::Roommates>>(std::unique_ptr<campion::stable_matching::Roommates>(campion::stable_matching::Roommates::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::stable_matching::Roommates>, campion::stable_matching::ModelError>(campion::diplomat::Err<campion::stable_matching::ModelError>(campion::stable_matching::ModelError::FromFFI(result.err)));
}

inline const campion::stable_matching::capi::RoommatesBuilder* campion::stable_matching::RoommatesBuilder::AsFFI() const {
    return reinterpret_cast<const campion::stable_matching::capi::RoommatesBuilder*>(this);
}

inline campion::stable_matching::capi::RoommatesBuilder* campion::stable_matching::RoommatesBuilder::AsFFI() {
    return reinterpret_cast<campion::stable_matching::capi::RoommatesBuilder*>(this);
}

inline const campion::stable_matching::RoommatesBuilder* campion::stable_matching::RoommatesBuilder::FromFFI(const campion::stable_matching::capi::RoommatesBuilder* ptr) {
    return reinterpret_cast<const campion::stable_matching::RoommatesBuilder*>(ptr);
}

inline campion::stable_matching::RoommatesBuilder* campion::stable_matching::RoommatesBuilder::FromFFI(campion::stable_matching::capi::RoommatesBuilder* ptr) {
    return reinterpret_cast<campion::stable_matching::RoommatesBuilder*>(ptr);
}

inline void campion::stable_matching::RoommatesBuilder::operator delete(void* ptr) {
    campion::stable_matching::capi::campion_stable_matching_RoommatesBuilder_destroy(reinterpret_cast<campion::stable_matching::capi::RoommatesBuilder*>(ptr));
}


#endif // CAMPION_stable_matching_RoommatesBuilder_HPP
