#ifndef CAMPION_path_search_SimplePaths_HPP
#define CAMPION_path_search_SimplePaths_HPP

#include "SimplePaths.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::path_search {
namespace capi {
    extern "C" {

    campion::diplomat::capi::DiplomatI64View campion_path_search_SimplePaths_lengths(const campion::path_search::capi::SimplePaths* self);

    campion::diplomat::capi::DiplomatU32View campion_path_search_SimplePaths_edges(const campion::path_search::capi::SimplePaths* self);

    campion::diplomat::capi::DiplomatUsizeView campion_path_search_SimplePaths_offsets(const campion::path_search::capi::SimplePaths* self);

    void campion_path_search_SimplePaths_destroy(SimplePaths* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const int64_t> campion::path_search::SimplePaths::lengths() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_SimplePaths_lengths(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::path_search::SimplePaths::edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_SimplePaths_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const size_t> campion::path_search::SimplePaths::offsets() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_SimplePaths_offsets(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline const campion::path_search::capi::SimplePaths* campion::path_search::SimplePaths::AsFFI() const {
    return reinterpret_cast<const campion::path_search::capi::SimplePaths*>(this);
}

inline campion::path_search::capi::SimplePaths* campion::path_search::SimplePaths::AsFFI() {
    return reinterpret_cast<campion::path_search::capi::SimplePaths*>(this);
}

inline const campion::path_search::SimplePaths* campion::path_search::SimplePaths::FromFFI(const campion::path_search::capi::SimplePaths* ptr) {
    return reinterpret_cast<const campion::path_search::SimplePaths*>(ptr);
}

inline campion::path_search::SimplePaths* campion::path_search::SimplePaths::FromFFI(campion::path_search::capi::SimplePaths* ptr) {
    return reinterpret_cast<campion::path_search::SimplePaths*>(ptr);
}

inline void campion::path_search::SimplePaths::operator delete(void* ptr) {
    campion::path_search::capi::campion_path_search_SimplePaths_destroy(reinterpret_cast<campion::path_search::capi::SimplePaths*>(ptr));
}


#endif // CAMPION_path_search_SimplePaths_HPP
