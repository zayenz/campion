#ifndef CAMPION_graph_Embedding_HPP
#define CAMPION_graph_Embedding_HPP

#include "Embedding.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    campion::diplomat::capi::DiplomatU32View campion_graph_Embedding_rotation(const campion::graph::capi::Embedding* self);

    uint32_t campion_graph_Embedding_face_count(const campion::graph::capi::Embedding* self);

    void campion_graph_Embedding_destroy(Embedding* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const uint32_t> campion::graph::Embedding::rotation() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Embedding_rotation(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline uint32_t campion::graph::Embedding::face_count() const {
    auto result = campion::graph::capi::campion_graph_Embedding_face_count(this->AsFFI());
    return result;
}

inline const campion::graph::capi::Embedding* campion::graph::Embedding::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Embedding*>(this);
}

inline campion::graph::capi::Embedding* campion::graph::Embedding::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Embedding*>(this);
}

inline const campion::graph::Embedding* campion::graph::Embedding::FromFFI(const campion::graph::capi::Embedding* ptr) {
    return reinterpret_cast<const campion::graph::Embedding*>(ptr);
}

inline campion::graph::Embedding* campion::graph::Embedding::FromFFI(campion::graph::capi::Embedding* ptr) {
    return reinterpret_cast<campion::graph::Embedding*>(ptr);
}

inline void campion::graph::Embedding::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Embedding_destroy(reinterpret_cast<campion::graph::capi::Embedding*>(ptr));
}


#endif // CAMPION_graph_Embedding_HPP
