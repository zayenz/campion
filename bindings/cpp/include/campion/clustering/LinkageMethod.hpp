#ifndef CAMPION_clustering_LinkageMethod_HPP
#define CAMPION_clustering_LinkageMethod_HPP

#include "LinkageMethod.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::clustering {
namespace capi {

} // namespace capi
} // namespace

inline campion::clustering::capi::LinkageMethod campion::clustering::LinkageMethod::AsFFI() const {
    return static_cast<campion::clustering::capi::LinkageMethod>(value);
}

inline campion::clustering::LinkageMethod campion::clustering::LinkageMethod::FromFFI(campion::clustering::capi::LinkageMethod c_enum) {
    switch (c_enum) {
        case campion::clustering::capi::LinkageMethod_Single:
        case campion::clustering::capi::LinkageMethod_Complete:
        case campion::clustering::capi::LinkageMethod_Average:
        case campion::clustering::capi::LinkageMethod_Ward:
            return static_cast<campion::clustering::LinkageMethod::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_clustering_LinkageMethod_HPP
