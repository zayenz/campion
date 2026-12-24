#ifndef CAMPION_shop_scheduling_Instance_HPP
#define CAMPION_shop_scheduling_Instance_HPP

#include "Instance.d.hpp"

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
#include "Shop.hpp"


namespace campion::shop_scheduling {
namespace capi {
    extern "C" {

    typedef struct campion_shop_scheduling_Instance_read_result {union {campion::shop_scheduling::capi::Instance* ok; campion::shop_scheduling::capi::ReadError err;}; bool is_ok;} campion_shop_scheduling_Instance_read_result;
    campion_shop_scheduling_Instance_read_result campion_shop_scheduling_Instance_read(campion::diplomat::capi::DiplomatU8View input);

    typedef struct campion_shop_scheduling_Instance_read_taillard_result {union {campion::shop_scheduling::capi::Instance* ok; campion::shop_scheduling::capi::ReadError err;}; bool is_ok;} campion_shop_scheduling_Instance_read_taillard_result;
    campion_shop_scheduling_Instance_read_taillard_result campion_shop_scheduling_Instance_read_taillard(campion::diplomat::capi::DiplomatU8View input);

    campion::shop_scheduling::capi::Shop campion_shop_scheduling_Instance_shop(const campion::shop_scheduling::capi::Instance* self);

    size_t campion_shop_scheduling_Instance_machine_count(const campion::shop_scheduling::capi::Instance* self);

    size_t campion_shop_scheduling_Instance_job_count(const campion::shop_scheduling::capi::Instance* self);

    size_t campion_shop_scheduling_Instance_operation_count(const campion::shop_scheduling::capi::Instance* self);

    bool campion_shop_scheduling_Instance_equals(const campion::shop_scheduling::capi::Instance* self, const campion::shop_scheduling::capi::Instance* other);

    void campion_shop_scheduling_Instance_destroy(Instance* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::result<std::unique_ptr<campion::shop_scheduling::Instance>, campion::shop_scheduling::ReadError> campion::shop_scheduling::Instance::read(campion::diplomat::span<const uint8_t> input) {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_Instance_read({input.data(), input.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::shop_scheduling::Instance>, campion::shop_scheduling::ReadError>(campion::diplomat::Ok<std::unique_ptr<campion::shop_scheduling::Instance>>(std::unique_ptr<campion::shop_scheduling::Instance>(campion::shop_scheduling::Instance::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::shop_scheduling::Instance>, campion::shop_scheduling::ReadError>(campion::diplomat::Err<campion::shop_scheduling::ReadError>(campion::shop_scheduling::ReadError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::unique_ptr<campion::shop_scheduling::Instance>, campion::shop_scheduling::ReadError> campion::shop_scheduling::Instance::read_taillard(campion::diplomat::span<const uint8_t> input) {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_Instance_read_taillard({input.data(), input.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::shop_scheduling::Instance>, campion::shop_scheduling::ReadError>(campion::diplomat::Ok<std::unique_ptr<campion::shop_scheduling::Instance>>(std::unique_ptr<campion::shop_scheduling::Instance>(campion::shop_scheduling::Instance::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::shop_scheduling::Instance>, campion::shop_scheduling::ReadError>(campion::diplomat::Err<campion::shop_scheduling::ReadError>(campion::shop_scheduling::ReadError::FromFFI(result.err)));
}

inline campion::shop_scheduling::Shop campion::shop_scheduling::Instance::shop() const {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_Instance_shop(this->AsFFI());
    return campion::shop_scheduling::Shop::FromFFI(result);
}

inline size_t campion::shop_scheduling::Instance::machine_count() const {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_Instance_machine_count(this->AsFFI());
    return result;
}

inline size_t campion::shop_scheduling::Instance::job_count() const {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_Instance_job_count(this->AsFFI());
    return result;
}

inline size_t campion::shop_scheduling::Instance::operation_count() const {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_Instance_operation_count(this->AsFFI());
    return result;
}

inline bool campion::shop_scheduling::Instance::equals(const campion::shop_scheduling::Instance& other) const {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_Instance_equals(this->AsFFI(),
        other.AsFFI());
    return result;
}

inline const campion::shop_scheduling::capi::Instance* campion::shop_scheduling::Instance::AsFFI() const {
    return reinterpret_cast<const campion::shop_scheduling::capi::Instance*>(this);
}

inline campion::shop_scheduling::capi::Instance* campion::shop_scheduling::Instance::AsFFI() {
    return reinterpret_cast<campion::shop_scheduling::capi::Instance*>(this);
}

inline const campion::shop_scheduling::Instance* campion::shop_scheduling::Instance::FromFFI(const campion::shop_scheduling::capi::Instance* ptr) {
    return reinterpret_cast<const campion::shop_scheduling::Instance*>(ptr);
}

inline campion::shop_scheduling::Instance* campion::shop_scheduling::Instance::FromFFI(campion::shop_scheduling::capi::Instance* ptr) {
    return reinterpret_cast<campion::shop_scheduling::Instance*>(ptr);
}

inline void campion::shop_scheduling::Instance::operator delete(void* ptr) {
    campion::shop_scheduling::capi::campion_shop_scheduling_Instance_destroy(reinterpret_cast<campion::shop_scheduling::capi::Instance*>(ptr));
}


#endif // CAMPION_shop_scheduling_Instance_HPP
