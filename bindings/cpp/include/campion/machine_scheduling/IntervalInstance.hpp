#ifndef CAMPION_machine_scheduling_IntervalInstance_HPP
#define CAMPION_machine_scheduling_IntervalInstance_HPP

#include "IntervalInstance.d.hpp"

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


namespace campion::machine_scheduling {
namespace capi {
    extern "C" {

    typedef struct campion_machine_scheduling_IntervalInstance_read_result {union {campion::machine_scheduling::capi::IntervalInstance* ok; campion::machine_scheduling::capi::ReadError err;}; bool is_ok;} campion_machine_scheduling_IntervalInstance_read_result;
    campion_machine_scheduling_IntervalInstance_read_result campion_machine_scheduling_IntervalInstance_read(campion::diplomat::capi::DiplomatU8View input);

    size_t campion_machine_scheduling_IntervalInstance_interval_count(const campion::machine_scheduling::capi::IntervalInstance* self);

    bool campion_machine_scheduling_IntervalInstance_equals(const campion::machine_scheduling::capi::IntervalInstance* self, const campion::machine_scheduling::capi::IntervalInstance* other);

    void campion_machine_scheduling_IntervalInstance_destroy(IntervalInstance* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::IntervalInstance>, campion::machine_scheduling::ReadError> campion::machine_scheduling::IntervalInstance::read(campion::diplomat::span<const uint8_t> input) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_IntervalInstance_read({input.data(), input.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::IntervalInstance>, campion::machine_scheduling::ReadError>(campion::diplomat::Ok<std::unique_ptr<campion::machine_scheduling::IntervalInstance>>(std::unique_ptr<campion::machine_scheduling::IntervalInstance>(campion::machine_scheduling::IntervalInstance::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::IntervalInstance>, campion::machine_scheduling::ReadError>(campion::diplomat::Err<campion::machine_scheduling::ReadError>(campion::machine_scheduling::ReadError::FromFFI(result.err)));
}

inline size_t campion::machine_scheduling::IntervalInstance::interval_count() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_IntervalInstance_interval_count(this->AsFFI());
    return result;
}

inline bool campion::machine_scheduling::IntervalInstance::equals(const campion::machine_scheduling::IntervalInstance& other) const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_IntervalInstance_equals(this->AsFFI(),
        other.AsFFI());
    return result;
}

inline const campion::machine_scheduling::capi::IntervalInstance* campion::machine_scheduling::IntervalInstance::AsFFI() const {
    return reinterpret_cast<const campion::machine_scheduling::capi::IntervalInstance*>(this);
}

inline campion::machine_scheduling::capi::IntervalInstance* campion::machine_scheduling::IntervalInstance::AsFFI() {
    return reinterpret_cast<campion::machine_scheduling::capi::IntervalInstance*>(this);
}

inline const campion::machine_scheduling::IntervalInstance* campion::machine_scheduling::IntervalInstance::FromFFI(const campion::machine_scheduling::capi::IntervalInstance* ptr) {
    return reinterpret_cast<const campion::machine_scheduling::IntervalInstance*>(ptr);
}

inline campion::machine_scheduling::IntervalInstance* campion::machine_scheduling::IntervalInstance::FromFFI(campion::machine_scheduling::capi::IntervalInstance* ptr) {
    return reinterpret_cast<campion::machine_scheduling::IntervalInstance*>(ptr);
}

inline void campion::machine_scheduling::IntervalInstance::operator delete(void* ptr) {
    campion::machine_scheduling::capi::campion_machine_scheduling_IntervalInstance_destroy(reinterpret_cast<campion::machine_scheduling::capi::IntervalInstance*>(ptr));
}


#endif // CAMPION_machine_scheduling_IntervalInstance_HPP
