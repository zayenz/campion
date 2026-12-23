#ifndef CAMPION_Cancellation_HPP
#define CAMPION_Cancellation_HPP

#include "Cancellation.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "diplomat_runtime.hpp"


namespace campion {
namespace capi {
    extern "C" {

    campion::capi::Cancellation* campion_Cancellation_create(void);

    void campion_Cancellation_cancel(const campion::capi::Cancellation* self);

    bool campion_Cancellation_is_cancelled(const campion::capi::Cancellation* self);

    void campion_Cancellation_destroy(Cancellation* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::Cancellation> campion::Cancellation::create() {
    auto result = campion::capi::campion_Cancellation_create();
    return std::unique_ptr<campion::Cancellation>(campion::Cancellation::FromFFI(result));
}

inline void campion::Cancellation::cancel() const {
    campion::capi::campion_Cancellation_cancel(this->AsFFI());
}

inline bool campion::Cancellation::is_cancelled() const {
    auto result = campion::capi::campion_Cancellation_is_cancelled(this->AsFFI());
    return result;
}

inline const campion::capi::Cancellation* campion::Cancellation::AsFFI() const {
    return reinterpret_cast<const campion::capi::Cancellation*>(this);
}

inline campion::capi::Cancellation* campion::Cancellation::AsFFI() {
    return reinterpret_cast<campion::capi::Cancellation*>(this);
}

inline const campion::Cancellation* campion::Cancellation::FromFFI(const campion::capi::Cancellation* ptr) {
    return reinterpret_cast<const campion::Cancellation*>(ptr);
}

inline campion::Cancellation* campion::Cancellation::FromFFI(campion::capi::Cancellation* ptr) {
    return reinterpret_cast<campion::Cancellation*>(ptr);
}

inline void campion::Cancellation::operator delete(void* ptr) {
    campion::capi::campion_Cancellation_destroy(reinterpret_cast<campion::capi::Cancellation*>(ptr));
}


#endif // CAMPION_Cancellation_HPP
