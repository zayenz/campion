#ifndef CAMPION_graph_Int64CutTree_HPP
#define CAMPION_graph_Int64CutTree_HPP

#include "Int64CutTree.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Subtree.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    campion::diplomat::capi::DiplomatU32View campion_graph_Int64CutTree_children(const campion::graph::capi::Int64CutTree* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Int64CutTree_parents(const campion::graph::capi::Int64CutTree* self);

    campion::diplomat::capi::DiplomatI64View campion_graph_Int64CutTree_values(const campion::graph::capi::Int64CutTree* self);

    int64_t campion_graph_Int64CutTree_total(const campion::graph::capi::Int64CutTree* self);

    typedef struct campion_graph_Int64CutTree_minimum_cut_result {union {int64_t ok; }; bool is_ok;} campion_graph_Int64CutTree_minimum_cut_result;
    campion_graph_Int64CutTree_minimum_cut_result campion_graph_Int64CutTree_minimum_cut(const campion::graph::capi::Int64CutTree* self, uint32_t first, uint32_t second);

    campion::graph::capi::Subtree* campion_graph_Int64CutTree_side(const campion::graph::capi::Int64CutTree* self, uint32_t child);

    void campion_graph_Int64CutTree_destroy(Int64CutTree* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const uint32_t> campion::graph::Int64CutTree::children() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Int64CutTree_children(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::Int64CutTree::parents() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Int64CutTree_parents(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::graph::Int64CutTree::values() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Int64CutTree_values(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline int64_t campion::graph::Int64CutTree::total() const {
    auto result = campion::graph::capi::campion_graph_Int64CutTree_total(this->AsFFI());
    return result;
}

inline std::optional<int64_t> campion::graph::Int64CutTree::minimum_cut(uint32_t first, uint32_t second) const {
    auto result = campion::graph::capi::campion_graph_Int64CutTree_minimum_cut(this->AsFFI(),
        first,
        second);
    return result.is_ok ? std::optional<int64_t>(result.ok) : std::nullopt;
}

inline campion::diplomat::maybe_null<std::unique_ptr<campion::graph::Subtree>> campion::graph::Int64CutTree::side(uint32_t child) const {
    auto result = campion::graph::capi::campion_graph_Int64CutTree_side(this->AsFFI(),
        child);
    return std::unique_ptr<campion::graph::Subtree>(campion::graph::Subtree::FromFFI(result));
}

inline const campion::graph::capi::Int64CutTree* campion::graph::Int64CutTree::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Int64CutTree*>(this);
}

inline campion::graph::capi::Int64CutTree* campion::graph::Int64CutTree::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Int64CutTree*>(this);
}

inline const campion::graph::Int64CutTree* campion::graph::Int64CutTree::FromFFI(const campion::graph::capi::Int64CutTree* ptr) {
    return reinterpret_cast<const campion::graph::Int64CutTree*>(ptr);
}

inline campion::graph::Int64CutTree* campion::graph::Int64CutTree::FromFFI(campion::graph::capi::Int64CutTree* ptr) {
    return reinterpret_cast<campion::graph::Int64CutTree*>(ptr);
}

inline void campion::graph::Int64CutTree::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Int64CutTree_destroy(reinterpret_cast<campion::graph::capi::Int64CutTree*>(ptr));
}


#endif // CAMPION_graph_Int64CutTree_HPP
