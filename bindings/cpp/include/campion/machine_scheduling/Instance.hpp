#ifndef CAMPION_machine_scheduling_Instance_HPP
#define CAMPION_machine_scheduling_Instance_HPP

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
#include "Objective.hpp"
#include "ReadError.hpp"


namespace campion::machine_scheduling {
namespace capi {
    extern "C" {

    typedef struct campion_machine_scheduling_Instance_read_result {union {campion::machine_scheduling::capi::Instance* ok; campion::machine_scheduling::capi::ReadError err;}; bool is_ok;} campion_machine_scheduling_Instance_read_result;
    campion_machine_scheduling_Instance_read_result campion_machine_scheduling_Instance_read(campion::diplomat::capi::DiplomatU8View input);

    size_t campion_machine_scheduling_Instance_job_count(const campion::machine_scheduling::capi::Instance* self);

    size_t campion_machine_scheduling_Instance_machine_count(const campion::machine_scheduling::capi::Instance* self);

    campion::machine_scheduling::capi::Objective campion_machine_scheduling_Instance_objective(const campion::machine_scheduling::capi::Instance* self);

    bool campion_machine_scheduling_Instance_equals(const campion::machine_scheduling::capi::Instance* self, const campion::machine_scheduling::capi::Instance* other);

    void campion_machine_scheduling_Instance_destroy(Instance* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Instance>, campion::machine_scheduling::ReadError> campion::machine_scheduling::Instance::read(campion::diplomat::span<const uint8_t> input) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_Instance_read({input.data(), input.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Instance>, campion::machine_scheduling::ReadError>(campion::diplomat::Ok<std::unique_ptr<campion::machine_scheduling::Instance>>(std::unique_ptr<campion::machine_scheduling::Instance>(campion::machine_scheduling::Instance::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Instance>, campion::machine_scheduling::ReadError>(campion::diplomat::Err<campion::machine_scheduling::ReadError>(campion::machine_scheduling::ReadError::FromFFI(result.err)));
}

inline size_t campion::machine_scheduling::Instance::job_count() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_Instance_job_count(this->AsFFI());
    return result;
}

inline size_t campion::machine_scheduling::Instance::machine_count() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_Instance_machine_count(this->AsFFI());
    return result;
}

inline campion::machine_scheduling::Objective campion::machine_scheduling::Instance::objective() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_Instance_objective(this->AsFFI());
    return campion::machine_scheduling::Objective::FromFFI(result);
}

inline bool campion::machine_scheduling::Instance::equals(const campion::machine_scheduling::Instance& other) const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_Instance_equals(this->AsFFI(),
        other.AsFFI());
    return result;
}

inline const campion::machine_scheduling::capi::Instance* campion::machine_scheduling::Instance::AsFFI() const {
    return reinterpret_cast<const campion::machine_scheduling::capi::Instance*>(this);
}

inline campion::machine_scheduling::capi::Instance* campion::machine_scheduling::Instance::AsFFI() {
    return reinterpret_cast<campion::machine_scheduling::capi::Instance*>(this);
}

inline const campion::machine_scheduling::Instance* campion::machine_scheduling::Instance::FromFFI(const campion::machine_scheduling::capi::Instance* ptr) {
    return reinterpret_cast<const campion::machine_scheduling::Instance*>(ptr);
}

inline campion::machine_scheduling::Instance* campion::machine_scheduling::Instance::FromFFI(campion::machine_scheduling::capi::Instance* ptr) {
    return reinterpret_cast<campion::machine_scheduling::Instance*>(ptr);
}

inline void campion::machine_scheduling::Instance::operator delete(void* ptr) {
    campion::machine_scheduling::capi::campion_machine_scheduling_Instance_destroy(reinterpret_cast<campion::machine_scheduling::capi::Instance*>(ptr));
}


#endif // CAMPION_machine_scheduling_Instance_HPP
