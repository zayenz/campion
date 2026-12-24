#ifndef CAMPION_shop_scheduling_InstanceBuilder_HPP
#define CAMPION_shop_scheduling_InstanceBuilder_HPP

#include "InstanceBuilder.d.hpp"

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
#include "Instance.hpp"
#include "Shop.hpp"


namespace campion::shop_scheduling {
namespace capi {
    extern "C" {

    campion::shop_scheduling::capi::InstanceBuilder* campion_shop_scheduling_InstanceBuilder_create(campion::shop_scheduling::capi::Shop shop, size_t machine_count);

    typedef struct campion_shop_scheduling_InstanceBuilder_add_job_result {union {size_t ok; campion::shop_scheduling::capi::BuildError err;}; bool is_ok;} campion_shop_scheduling_InstanceBuilder_add_job_result;
    campion_shop_scheduling_InstanceBuilder_add_job_result campion_shop_scheduling_InstanceBuilder_add_job(campion::shop_scheduling::capi::InstanceBuilder* self, campion::diplomat::capi::DiplomatUsizeView machines, campion::diplomat::capi::DiplomatI64View processing_times);

    typedef struct campion_shop_scheduling_InstanceBuilder_build_result {union {campion::shop_scheduling::capi::Instance* ok; campion::shop_scheduling::capi::BuildError err;}; bool is_ok;} campion_shop_scheduling_InstanceBuilder_build_result;
    campion_shop_scheduling_InstanceBuilder_build_result campion_shop_scheduling_InstanceBuilder_build(campion::shop_scheduling::capi::InstanceBuilder* self);

    void campion_shop_scheduling_InstanceBuilder_destroy(InstanceBuilder* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::shop_scheduling::InstanceBuilder> campion::shop_scheduling::InstanceBuilder::create(campion::shop_scheduling::Shop shop, size_t machine_count) {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_InstanceBuilder_create(shop.AsFFI(),
        machine_count);
    return std::unique_ptr<campion::shop_scheduling::InstanceBuilder>(campion::shop_scheduling::InstanceBuilder::FromFFI(result));
}

inline campion::diplomat::result<size_t, campion::shop_scheduling::BuildError> campion::shop_scheduling::InstanceBuilder::add_job(campion::diplomat::span<const size_t> machines, campion::diplomat::span<const int64_t> processing_times) {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_InstanceBuilder_add_job(this->AsFFI(),
        {machines.data(), machines.size()},
        {processing_times.data(), processing_times.size()});
    return result.is_ok ? campion::diplomat::result<size_t, campion::shop_scheduling::BuildError>(campion::diplomat::Ok<size_t>(result.ok)) : campion::diplomat::result<size_t, campion::shop_scheduling::BuildError>(campion::diplomat::Err<campion::shop_scheduling::BuildError>(campion::shop_scheduling::BuildError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::unique_ptr<campion::shop_scheduling::Instance>, campion::shop_scheduling::BuildError> campion::shop_scheduling::InstanceBuilder::build() {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_InstanceBuilder_build(this->AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::shop_scheduling::Instance>, campion::shop_scheduling::BuildError>(campion::diplomat::Ok<std::unique_ptr<campion::shop_scheduling::Instance>>(std::unique_ptr<campion::shop_scheduling::Instance>(campion::shop_scheduling::Instance::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::shop_scheduling::Instance>, campion::shop_scheduling::BuildError>(campion::diplomat::Err<campion::shop_scheduling::BuildError>(campion::shop_scheduling::BuildError::FromFFI(result.err)));
}

inline const campion::shop_scheduling::capi::InstanceBuilder* campion::shop_scheduling::InstanceBuilder::AsFFI() const {
    return reinterpret_cast<const campion::shop_scheduling::capi::InstanceBuilder*>(this);
}

inline campion::shop_scheduling::capi::InstanceBuilder* campion::shop_scheduling::InstanceBuilder::AsFFI() {
    return reinterpret_cast<campion::shop_scheduling::capi::InstanceBuilder*>(this);
}

inline const campion::shop_scheduling::InstanceBuilder* campion::shop_scheduling::InstanceBuilder::FromFFI(const campion::shop_scheduling::capi::InstanceBuilder* ptr) {
    return reinterpret_cast<const campion::shop_scheduling::InstanceBuilder*>(ptr);
}

inline campion::shop_scheduling::InstanceBuilder* campion::shop_scheduling::InstanceBuilder::FromFFI(campion::shop_scheduling::capi::InstanceBuilder* ptr) {
    return reinterpret_cast<campion::shop_scheduling::InstanceBuilder*>(ptr);
}

inline void campion::shop_scheduling::InstanceBuilder::operator delete(void* ptr) {
    campion::shop_scheduling::capi::campion_shop_scheduling_InstanceBuilder_destroy(reinterpret_cast<campion::shop_scheduling::capi::InstanceBuilder*>(ptr));
}


#endif // CAMPION_shop_scheduling_InstanceBuilder_HPP
