#ifndef CAMPION_clustering_Points_HPP
#define CAMPION_clustering_Points_HPP

#include "Points.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "ReadError.hpp"
#include "../diplomat_runtime.hpp"


namespace campion::clustering {
namespace capi {
    extern "C" {

    typedef struct campion_clustering_Points_read_result {union {campion::clustering::capi::Points* ok; campion::clustering::capi::ReadError err;}; bool is_ok;} campion_clustering_Points_read_result;
    campion_clustering_Points_read_result campion_clustering_Points_read(campion::diplomat::capi::DiplomatU8View input);

    campion::diplomat::capi::DiplomatF64View campion_clustering_Points_coordinates(const campion::clustering::capi::Points* self);

    size_t campion_clustering_Points_point_count(const campion::clustering::capi::Points* self);

    size_t campion_clustering_Points_dimension(const campion::clustering::capi::Points* self);

    void campion_clustering_Points_destroy(Points* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::result<std::unique_ptr<campion::clustering::Points>, campion::clustering::ReadError> campion::clustering::Points::read(campion::diplomat::span<const uint8_t> input) {
    auto result = campion::clustering::capi::campion_clustering_Points_read({input.data(), input.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Points>, campion::clustering::ReadError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Points>>(std::unique_ptr<campion::clustering::Points>(campion::clustering::Points::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Points>, campion::clustering::ReadError>(campion::diplomat::Err<campion::clustering::ReadError>(campion::clustering::ReadError::FromFFI(result.err)));
}

inline campion::diplomat::span<const double> campion::clustering::Points::coordinates() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::clustering::capi::campion_clustering_Points_coordinates(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline size_t campion::clustering::Points::point_count() const {
    auto result = campion::clustering::capi::campion_clustering_Points_point_count(this->AsFFI());
    return result;
}

inline size_t campion::clustering::Points::dimension() const {
    auto result = campion::clustering::capi::campion_clustering_Points_dimension(this->AsFFI());
    return result;
}

inline const campion::clustering::capi::Points* campion::clustering::Points::AsFFI() const {
    return reinterpret_cast<const campion::clustering::capi::Points*>(this);
}

inline campion::clustering::capi::Points* campion::clustering::Points::AsFFI() {
    return reinterpret_cast<campion::clustering::capi::Points*>(this);
}

inline const campion::clustering::Points* campion::clustering::Points::FromFFI(const campion::clustering::capi::Points* ptr) {
    return reinterpret_cast<const campion::clustering::Points*>(ptr);
}

inline campion::clustering::Points* campion::clustering::Points::FromFFI(campion::clustering::capi::Points* ptr) {
    return reinterpret_cast<campion::clustering::Points*>(ptr);
}

inline void campion::clustering::Points::operator delete(void* ptr) {
    campion::clustering::capi::campion_clustering_Points_destroy(reinterpret_cast<campion::clustering::capi::Points*>(ptr));
}


#endif // CAMPION_clustering_Points_HPP
