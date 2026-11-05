#ifndef CAMPION_pbqp_Int64GraphBuilder_HPP
#define CAMPION_pbqp_Int64GraphBuilder_HPP

#include "Int64GraphBuilder.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "BuildError.hpp"
#include "Int64Graph.hpp"


namespace campion::pbqp {
namespace capi {
    extern "C" {

    campion::pbqp::capi::Int64GraphBuilder* campion_pbqp_Int64GraphBuilder_create(void);

    typedef struct campion_pbqp_Int64GraphBuilder_add_node_result {union {size_t ok; campion::pbqp::capi::BuildError err;}; bool is_ok;} campion_pbqp_Int64GraphBuilder_add_node_result;
    campion_pbqp_Int64GraphBuilder_add_node_result campion_pbqp_Int64GraphBuilder_add_node(campion::pbqp::capi::Int64GraphBuilder* self, campion::diplomat::capi::DiplomatI64View costs);

    typedef struct campion_pbqp_Int64GraphBuilder_add_edge_result {union {size_t ok; campion::pbqp::capi::BuildError err;}; bool is_ok;} campion_pbqp_Int64GraphBuilder_add_edge_result;
    campion_pbqp_Int64GraphBuilder_add_edge_result campion_pbqp_Int64GraphBuilder_add_edge(campion::pbqp::capi::Int64GraphBuilder* self, size_t first, size_t second, size_t rows, size_t cols, campion::diplomat::capi::DiplomatI64View costs);

    typedef struct campion_pbqp_Int64GraphBuilder_label_node_result {union { campion::pbqp::capi::BuildError err;}; bool is_ok;} campion_pbqp_Int64GraphBuilder_label_node_result;
    campion_pbqp_Int64GraphBuilder_label_node_result campion_pbqp_Int64GraphBuilder_label_node(campion::pbqp::capi::Int64GraphBuilder* self, size_t node, campion::diplomat::capi::DiplomatStringView label);

    typedef struct campion_pbqp_Int64GraphBuilder_label_options_result {union { campion::pbqp::capi::BuildError err;}; bool is_ok;} campion_pbqp_Int64GraphBuilder_label_options_result;
    campion_pbqp_Int64GraphBuilder_label_options_result campion_pbqp_Int64GraphBuilder_label_options(campion::pbqp::capi::Int64GraphBuilder* self, size_t node, campion::diplomat::capi::DiplomatStringsView labels);

    typedef struct campion_pbqp_Int64GraphBuilder_build_result {union {campion::pbqp::capi::Int64Graph* ok; campion::pbqp::capi::BuildError err;}; bool is_ok;} campion_pbqp_Int64GraphBuilder_build_result;
    campion_pbqp_Int64GraphBuilder_build_result campion_pbqp_Int64GraphBuilder_build(campion::pbqp::capi::Int64GraphBuilder* self);

    void campion_pbqp_Int64GraphBuilder_destroy(Int64GraphBuilder* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::pbqp::Int64GraphBuilder> campion::pbqp::Int64GraphBuilder::create() {
    auto result = campion::pbqp::capi::campion_pbqp_Int64GraphBuilder_create();
    return std::unique_ptr<campion::pbqp::Int64GraphBuilder>(campion::pbqp::Int64GraphBuilder::FromFFI(result));
}

inline campion::diplomat::result<size_t, campion::pbqp::BuildError> campion::pbqp::Int64GraphBuilder::add_node(campion::diplomat::span<const int64_t> costs) {
    auto result = campion::pbqp::capi::campion_pbqp_Int64GraphBuilder_add_node(this->AsFFI(),
        {costs.data(), costs.size()});
    return result.is_ok ? campion::diplomat::result<size_t, campion::pbqp::BuildError>(campion::diplomat::Ok<size_t>(result.ok)) : campion::diplomat::result<size_t, campion::pbqp::BuildError>(campion::diplomat::Err<campion::pbqp::BuildError>(campion::pbqp::BuildError::FromFFI(result.err)));
}

inline campion::diplomat::result<size_t, campion::pbqp::BuildError> campion::pbqp::Int64GraphBuilder::add_edge(size_t first, size_t second, size_t rows, size_t cols, campion::diplomat::span<const int64_t> costs) {
    auto result = campion::pbqp::capi::campion_pbqp_Int64GraphBuilder_add_edge(this->AsFFI(),
        first,
        second,
        rows,
        cols,
        {costs.data(), costs.size()});
    return result.is_ok ? campion::diplomat::result<size_t, campion::pbqp::BuildError>(campion::diplomat::Ok<size_t>(result.ok)) : campion::diplomat::result<size_t, campion::pbqp::BuildError>(campion::diplomat::Err<campion::pbqp::BuildError>(campion::pbqp::BuildError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::monostate, campion::pbqp::BuildError> campion::pbqp::Int64GraphBuilder::label_node(size_t node, std::string_view label) {
    auto result = campion::pbqp::capi::campion_pbqp_Int64GraphBuilder_label_node(this->AsFFI(),
        node,
        {label.data(), label.size()});
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::pbqp::BuildError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::pbqp::BuildError>(campion::diplomat::Err<campion::pbqp::BuildError>(campion::pbqp::BuildError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::monostate, campion::pbqp::BuildError> campion::pbqp::Int64GraphBuilder::label_options(size_t node, campion::diplomat::span<const diplomat::string_view_for_slice> labels) {
    auto result = campion::pbqp::capi::campion_pbqp_Int64GraphBuilder_label_options(this->AsFFI(),
        node,
        {reinterpret_cast<const campion::diplomat::capi::DiplomatStringView*>(labels.data()), labels.size()});
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::pbqp::BuildError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::pbqp::BuildError>(campion::diplomat::Err<campion::pbqp::BuildError>(campion::pbqp::BuildError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Graph>, campion::pbqp::BuildError> campion::pbqp::Int64GraphBuilder::build() {
    auto result = campion::pbqp::capi::campion_pbqp_Int64GraphBuilder_build(this->AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Graph>, campion::pbqp::BuildError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Int64Graph>>(std::unique_ptr<campion::pbqp::Int64Graph>(campion::pbqp::Int64Graph::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Graph>, campion::pbqp::BuildError>(campion::diplomat::Err<campion::pbqp::BuildError>(campion::pbqp::BuildError::FromFFI(result.err)));
}

inline const campion::pbqp::capi::Int64GraphBuilder* campion::pbqp::Int64GraphBuilder::AsFFI() const {
    return reinterpret_cast<const campion::pbqp::capi::Int64GraphBuilder*>(this);
}

inline campion::pbqp::capi::Int64GraphBuilder* campion::pbqp::Int64GraphBuilder::AsFFI() {
    return reinterpret_cast<campion::pbqp::capi::Int64GraphBuilder*>(this);
}

inline const campion::pbqp::Int64GraphBuilder* campion::pbqp::Int64GraphBuilder::FromFFI(const campion::pbqp::capi::Int64GraphBuilder* ptr) {
    return reinterpret_cast<const campion::pbqp::Int64GraphBuilder*>(ptr);
}

inline campion::pbqp::Int64GraphBuilder* campion::pbqp::Int64GraphBuilder::FromFFI(campion::pbqp::capi::Int64GraphBuilder* ptr) {
    return reinterpret_cast<campion::pbqp::Int64GraphBuilder*>(ptr);
}

inline void campion::pbqp::Int64GraphBuilder::operator delete(void* ptr) {
    campion::pbqp::capi::campion_pbqp_Int64GraphBuilder_destroy(reinterpret_cast<campion::pbqp::capi::Int64GraphBuilder*>(ptr));
}


#endif // CAMPION_pbqp_Int64GraphBuilder_HPP
