#ifndef CAMPION_pbqp_Float64Graph_HPP
#define CAMPION_pbqp_Float64Graph_HPP

#include "Float64Graph.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::pbqp {
namespace capi {
    extern "C" {

    size_t campion_pbqp_Float64Graph_node_count(const campion::pbqp::capi::Float64Graph* self);

    typedef struct campion_pbqp_Float64Graph_node_label_result {union {campion::diplomat::capi::DiplomatStringView ok; }; bool is_ok;} campion_pbqp_Float64Graph_node_label_result;
    campion_pbqp_Float64Graph_node_label_result campion_pbqp_Float64Graph_node_label(const campion::pbqp::capi::Float64Graph* self, size_t node);

    typedef struct campion_pbqp_Float64Graph_option_label_result {union {campion::diplomat::capi::DiplomatStringView ok; }; bool is_ok;} campion_pbqp_Float64Graph_option_label_result;
    campion_pbqp_Float64Graph_option_label_result campion_pbqp_Float64Graph_option_label(const campion::pbqp::capi::Float64Graph* self, size_t node, size_t option);

    void campion_pbqp_Float64Graph_destroy(Float64Graph* self);

    } // extern "C"
} // namespace capi
} // namespace

inline size_t campion::pbqp::Float64Graph::node_count() const {
    auto result = campion::pbqp::capi::campion_pbqp_Float64Graph_node_count(this->AsFFI());
    return result;
}

inline std::optional<std::string_view> campion::pbqp::Float64Graph::node_label(size_t node) const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::pbqp::capi::campion_pbqp_Float64Graph_node_label(this->AsFFI(),
        node);
    return result.is_ok ? std::optional<std::string_view>(std::string_view(result.ok.data, result.ok.len)) : std::nullopt;
}

inline std::optional<std::string_view> campion::pbqp::Float64Graph::option_label(size_t node, size_t option) const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::pbqp::capi::campion_pbqp_Float64Graph_option_label(this->AsFFI(),
        node,
        option);
    return result.is_ok ? std::optional<std::string_view>(std::string_view(result.ok.data, result.ok.len)) : std::nullopt;
}

inline const campion::pbqp::capi::Float64Graph* campion::pbqp::Float64Graph::AsFFI() const {
    return reinterpret_cast<const campion::pbqp::capi::Float64Graph*>(this);
}

inline campion::pbqp::capi::Float64Graph* campion::pbqp::Float64Graph::AsFFI() {
    return reinterpret_cast<campion::pbqp::capi::Float64Graph*>(this);
}

inline const campion::pbqp::Float64Graph* campion::pbqp::Float64Graph::FromFFI(const campion::pbqp::capi::Float64Graph* ptr) {
    return reinterpret_cast<const campion::pbqp::Float64Graph*>(ptr);
}

inline campion::pbqp::Float64Graph* campion::pbqp::Float64Graph::FromFFI(campion::pbqp::capi::Float64Graph* ptr) {
    return reinterpret_cast<campion::pbqp::Float64Graph*>(ptr);
}

inline void campion::pbqp::Float64Graph::operator delete(void* ptr) {
    campion::pbqp::capi::campion_pbqp_Float64Graph_destroy(reinterpret_cast<campion::pbqp::capi::Float64Graph*>(ptr));
}


#endif // CAMPION_pbqp_Float64Graph_HPP
