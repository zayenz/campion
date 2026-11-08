#ifndef CAMPION_path_search_QueryWorkspace_HPP
#define CAMPION_path_search_QueryWorkspace_HPP

#include "QueryWorkspace.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "ContractionHierarchy.hpp"
#include "PathError.hpp"
#include "QueryStatus.hpp"


namespace campion::path_search {
namespace capi {
    extern "C" {

    campion::path_search::capi::QueryWorkspace* campion_path_search_QueryWorkspace_create(void);

    typedef struct campion_path_search_QueryWorkspace_query_result {union {campion::path_search::capi::QueryStatus ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_QueryWorkspace_query_result;
    campion_path_search_QueryWorkspace_query_result campion_path_search_QueryWorkspace_query(campion::path_search::capi::QueryWorkspace* self, const campion::path_search::capi::ContractionHierarchy* hierarchy, uint32_t source, uint32_t target);

    int64_t campion_path_search_QueryWorkspace_distance(const campion::path_search::capi::QueryWorkspace* self);

    campion::diplomat::capi::DiplomatU32View campion_path_search_QueryWorkspace_path(const campion::path_search::capi::QueryWorkspace* self);

    void campion_path_search_QueryWorkspace_destroy(QueryWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::path_search::QueryWorkspace> campion::path_search::QueryWorkspace::create() {
    auto result = campion::path_search::capi::campion_path_search_QueryWorkspace_create();
    return std::unique_ptr<campion::path_search::QueryWorkspace>(campion::path_search::QueryWorkspace::FromFFI(result));
}

inline campion::diplomat::result<campion::path_search::QueryStatus, campion::path_search::PathError> campion::path_search::QueryWorkspace::query(const campion::path_search::ContractionHierarchy& hierarchy, uint32_t source, uint32_t target) {
    auto result = campion::path_search::capi::campion_path_search_QueryWorkspace_query(this->AsFFI(),
        hierarchy.AsFFI(),
        source,
        target);
    return result.is_ok ? campion::diplomat::result<campion::path_search::QueryStatus, campion::path_search::PathError>(campion::diplomat::Ok<campion::path_search::QueryStatus>(campion::path_search::QueryStatus::FromFFI(result.ok))) : campion::diplomat::result<campion::path_search::QueryStatus, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}

inline int64_t campion::path_search::QueryWorkspace::distance() const {
    auto result = campion::path_search::capi::campion_path_search_QueryWorkspace_distance(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const uint32_t> campion::path_search::QueryWorkspace::path() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_QueryWorkspace_path(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::path_search::capi::QueryWorkspace* campion::path_search::QueryWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::path_search::capi::QueryWorkspace*>(this);
}

inline campion::path_search::capi::QueryWorkspace* campion::path_search::QueryWorkspace::AsFFI() {
    return reinterpret_cast<campion::path_search::capi::QueryWorkspace*>(this);
}

inline const campion::path_search::QueryWorkspace* campion::path_search::QueryWorkspace::FromFFI(const campion::path_search::capi::QueryWorkspace* ptr) {
    return reinterpret_cast<const campion::path_search::QueryWorkspace*>(ptr);
}

inline campion::path_search::QueryWorkspace* campion::path_search::QueryWorkspace::FromFFI(campion::path_search::capi::QueryWorkspace* ptr) {
    return reinterpret_cast<campion::path_search::QueryWorkspace*>(ptr);
}

inline void campion::path_search::QueryWorkspace::operator delete(void* ptr) {
    campion::path_search::capi::campion_path_search_QueryWorkspace_destroy(reinterpret_cast<campion::path_search::capi::QueryWorkspace*>(ptr));
}


#endif // CAMPION_path_search_QueryWorkspace_HPP
