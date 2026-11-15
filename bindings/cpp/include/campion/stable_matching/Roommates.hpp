#ifndef CAMPION_stable_matching_Roommates_HPP
#define CAMPION_stable_matching_Roommates_HPP

#include "Roommates.d.hpp"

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

    typedef struct campion_stable_matching_Roommates_read_result {union {campion::stable_matching::capi::Roommates* ok; campion::stable_matching::capi::ReadError err;}; bool is_ok;} campion_stable_matching_Roommates_read_result;
    campion_stable_matching_Roommates_read_result campion_stable_matching_Roommates_read(campion::diplomat::capi::DiplomatU8View input);

    uint32_t campion_stable_matching_Roommates_agent_count(const campion::stable_matching::capi::Roommates* self);

    void campion_stable_matching_Roommates_destroy(Roommates* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::result<std::unique_ptr<campion::stable_matching::Roommates>, campion::stable_matching::ReadError> campion::stable_matching::Roommates::read(campion::diplomat::span<const uint8_t> input) {
    auto result = campion::stable_matching::capi::campion_stable_matching_Roommates_read({input.data(), input.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::stable_matching::Roommates>, campion::stable_matching::ReadError>(campion::diplomat::Ok<std::unique_ptr<campion::stable_matching::Roommates>>(std::unique_ptr<campion::stable_matching::Roommates>(campion::stable_matching::Roommates::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::stable_matching::Roommates>, campion::stable_matching::ReadError>(campion::diplomat::Err<campion::stable_matching::ReadError>(campion::stable_matching::ReadError::FromFFI(result.err)));
}

inline uint32_t campion::stable_matching::Roommates::agent_count() const {
    auto result = campion::stable_matching::capi::campion_stable_matching_Roommates_agent_count(this->AsFFI());
    return result;
}

inline const campion::stable_matching::capi::Roommates* campion::stable_matching::Roommates::AsFFI() const {
    return reinterpret_cast<const campion::stable_matching::capi::Roommates*>(this);
}

inline campion::stable_matching::capi::Roommates* campion::stable_matching::Roommates::AsFFI() {
    return reinterpret_cast<campion::stable_matching::capi::Roommates*>(this);
}

inline const campion::stable_matching::Roommates* campion::stable_matching::Roommates::FromFFI(const campion::stable_matching::capi::Roommates* ptr) {
    return reinterpret_cast<const campion::stable_matching::Roommates*>(ptr);
}

inline campion::stable_matching::Roommates* campion::stable_matching::Roommates::FromFFI(campion::stable_matching::capi::Roommates* ptr) {
    return reinterpret_cast<campion::stable_matching::Roommates*>(ptr);
}

inline void campion::stable_matching::Roommates::operator delete(void* ptr) {
    campion::stable_matching::capi::campion_stable_matching_Roommates_destroy(reinterpret_cast<campion::stable_matching::capi::Roommates*>(ptr));
}


#endif // CAMPION_stable_matching_Roommates_HPP
