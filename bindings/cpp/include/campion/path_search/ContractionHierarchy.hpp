#ifndef CAMPION_path_search_ContractionHierarchy_HPP
#define CAMPION_path_search_ContractionHierarchy_HPP

#include "ContractionHierarchy.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "../graph/Digraph.hpp"
#include "PathError.hpp"


namespace campion::path_search {
namespace capi {
    extern "C" {

    typedef struct campion_path_search_ContractionHierarchy_create_result {union {campion::path_search::capi::ContractionHierarchy* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_ContractionHierarchy_create_result;
    campion_path_search_ContractionHierarchy_create_result campion_path_search_ContractionHierarchy_create(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View weights);

    uint32_t campion_path_search_ContractionHierarchy_node_count(const campion::path_search::capi::ContractionHierarchy* self);

    size_t campion_path_search_ContractionHierarchy_shortcut_count(const campion::path_search::capi::ContractionHierarchy* self);

    void campion_path_search_ContractionHierarchy_destroy(ContractionHierarchy* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::result<std::unique_ptr<campion::path_search::ContractionHierarchy>, campion::path_search::PathError> campion::path_search::ContractionHierarchy::create(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> weights) {
    auto result = campion::path_search::capi::campion_path_search_ContractionHierarchy_create(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::ContractionHierarchy>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::ContractionHierarchy>>(std::unique_ptr<campion::path_search::ContractionHierarchy>(campion::path_search::ContractionHierarchy::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::ContractionHierarchy>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}

inline uint32_t campion::path_search::ContractionHierarchy::node_count() const {
    auto result = campion::path_search::capi::campion_path_search_ContractionHierarchy_node_count(this->AsFFI());
    return result;
}

inline size_t campion::path_search::ContractionHierarchy::shortcut_count() const {
    auto result = campion::path_search::capi::campion_path_search_ContractionHierarchy_shortcut_count(this->AsFFI());
    return result;
}

inline const campion::path_search::capi::ContractionHierarchy* campion::path_search::ContractionHierarchy::AsFFI() const {
    return reinterpret_cast<const campion::path_search::capi::ContractionHierarchy*>(this);
}

inline campion::path_search::capi::ContractionHierarchy* campion::path_search::ContractionHierarchy::AsFFI() {
    return reinterpret_cast<campion::path_search::capi::ContractionHierarchy*>(this);
}

inline const campion::path_search::ContractionHierarchy* campion::path_search::ContractionHierarchy::FromFFI(const campion::path_search::capi::ContractionHierarchy* ptr) {
    return reinterpret_cast<const campion::path_search::ContractionHierarchy*>(ptr);
}

inline campion::path_search::ContractionHierarchy* campion::path_search::ContractionHierarchy::FromFFI(campion::path_search::capi::ContractionHierarchy* ptr) {
    return reinterpret_cast<campion::path_search::ContractionHierarchy*>(ptr);
}

inline void campion::path_search::ContractionHierarchy::operator delete(void* ptr) {
    campion::path_search::capi::campion_path_search_ContractionHierarchy_destroy(reinterpret_cast<campion::path_search::capi::ContractionHierarchy*>(ptr));
}


#endif // CAMPION_path_search_ContractionHierarchy_HPP
