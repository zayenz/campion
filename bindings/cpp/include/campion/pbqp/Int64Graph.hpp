#ifndef CAMPION_pbqp_Int64Graph_HPP
#define CAMPION_pbqp_Int64Graph_HPP

#include "Int64Graph.d.hpp"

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


namespace campion::pbqp {
namespace capi {
    extern "C" {

    typedef struct campion_pbqp_Int64Graph_read_opengm_result {union {campion::pbqp::capi::Int64Graph* ok; campion::pbqp::capi::ReadError err;}; bool is_ok;} campion_pbqp_Int64Graph_read_opengm_result;
    campion_pbqp_Int64Graph_read_opengm_result campion_pbqp_Int64Graph_read_opengm(campion::diplomat::capi::DiplomatU8View input);

    size_t campion_pbqp_Int64Graph_node_count(const campion::pbqp::capi::Int64Graph* self);

    typedef struct campion_pbqp_Int64Graph_node_label_result {union {campion::diplomat::capi::DiplomatStringView ok; }; bool is_ok;} campion_pbqp_Int64Graph_node_label_result;
    campion_pbqp_Int64Graph_node_label_result campion_pbqp_Int64Graph_node_label(const campion::pbqp::capi::Int64Graph* self, size_t node);

    typedef struct campion_pbqp_Int64Graph_option_label_result {union {campion::diplomat::capi::DiplomatStringView ok; }; bool is_ok;} campion_pbqp_Int64Graph_option_label_result;
    campion_pbqp_Int64Graph_option_label_result campion_pbqp_Int64Graph_option_label(const campion::pbqp::capi::Int64Graph* self, size_t node, size_t option);

    void campion_pbqp_Int64Graph_destroy(Int64Graph* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Graph>, campion::pbqp::ReadError> campion::pbqp::Int64Graph::read_opengm(campion::diplomat::span<const uint8_t> input) {
    auto result = campion::pbqp::capi::campion_pbqp_Int64Graph_read_opengm({input.data(), input.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Graph>, campion::pbqp::ReadError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Int64Graph>>(std::unique_ptr<campion::pbqp::Int64Graph>(campion::pbqp::Int64Graph::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Graph>, campion::pbqp::ReadError>(campion::diplomat::Err<campion::pbqp::ReadError>(campion::pbqp::ReadError::FromFFI(result.err)));
}

inline size_t campion::pbqp::Int64Graph::node_count() const {
    auto result = campion::pbqp::capi::campion_pbqp_Int64Graph_node_count(this->AsFFI());
    return result;
}

inline std::optional<std::string_view> campion::pbqp::Int64Graph::node_label(size_t node) const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::pbqp::capi::campion_pbqp_Int64Graph_node_label(this->AsFFI(),
        node);
    return result.is_ok ? std::optional<std::string_view>(std::string_view(result.ok.data, result.ok.len)) : std::nullopt;
}

inline std::optional<std::string_view> campion::pbqp::Int64Graph::option_label(size_t node, size_t option) const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::pbqp::capi::campion_pbqp_Int64Graph_option_label(this->AsFFI(),
        node,
        option);
    return result.is_ok ? std::optional<std::string_view>(std::string_view(result.ok.data, result.ok.len)) : std::nullopt;
}

inline const campion::pbqp::capi::Int64Graph* campion::pbqp::Int64Graph::AsFFI() const {
    return reinterpret_cast<const campion::pbqp::capi::Int64Graph*>(this);
}

inline campion::pbqp::capi::Int64Graph* campion::pbqp::Int64Graph::AsFFI() {
    return reinterpret_cast<campion::pbqp::capi::Int64Graph*>(this);
}

inline const campion::pbqp::Int64Graph* campion::pbqp::Int64Graph::FromFFI(const campion::pbqp::capi::Int64Graph* ptr) {
    return reinterpret_cast<const campion::pbqp::Int64Graph*>(ptr);
}

inline campion::pbqp::Int64Graph* campion::pbqp::Int64Graph::FromFFI(campion::pbqp::capi::Int64Graph* ptr) {
    return reinterpret_cast<campion::pbqp::Int64Graph*>(ptr);
}

inline void campion::pbqp::Int64Graph::operator delete(void* ptr) {
    campion::pbqp::capi::campion_pbqp_Int64Graph_destroy(reinterpret_cast<campion::pbqp::capi::Int64Graph*>(ptr));
}


#endif // CAMPION_pbqp_Int64Graph_HPP
