#ifndef CAMPION_machine_scheduling_IntervalInstanceBuilder_HPP
#define CAMPION_machine_scheduling_IntervalInstanceBuilder_HPP

#include "IntervalInstanceBuilder.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "IntervalError.hpp"
#include "IntervalInstance.hpp"


namespace campion::machine_scheduling {
namespace capi {
    extern "C" {

    campion::machine_scheduling::capi::IntervalInstanceBuilder* campion_machine_scheduling_IntervalInstanceBuilder_create(void);

    size_t campion_machine_scheduling_IntervalInstanceBuilder_add_interval(campion::machine_scheduling::capi::IntervalInstanceBuilder* self, int64_t start, int64_t end, int64_t weight);

    typedef struct campion_machine_scheduling_IntervalInstanceBuilder_build_result {union {campion::machine_scheduling::capi::IntervalInstance* ok; campion::machine_scheduling::capi::IntervalError err;}; bool is_ok;} campion_machine_scheduling_IntervalInstanceBuilder_build_result;
    campion_machine_scheduling_IntervalInstanceBuilder_build_result campion_machine_scheduling_IntervalInstanceBuilder_build(campion::machine_scheduling::capi::IntervalInstanceBuilder* self);

    void campion_machine_scheduling_IntervalInstanceBuilder_destroy(IntervalInstanceBuilder* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::machine_scheduling::IntervalInstanceBuilder> campion::machine_scheduling::IntervalInstanceBuilder::create() {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_IntervalInstanceBuilder_create();
    return std::unique_ptr<campion::machine_scheduling::IntervalInstanceBuilder>(campion::machine_scheduling::IntervalInstanceBuilder::FromFFI(result));
}

inline size_t campion::machine_scheduling::IntervalInstanceBuilder::add_interval(int64_t start, int64_t end, int64_t weight) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_IntervalInstanceBuilder_add_interval(this->AsFFI(),
        start,
        end,
        weight);
    return result;
}

inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::IntervalInstance>, campion::machine_scheduling::IntervalError> campion::machine_scheduling::IntervalInstanceBuilder::build() {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_IntervalInstanceBuilder_build(this->AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::IntervalInstance>, campion::machine_scheduling::IntervalError>(campion::diplomat::Ok<std::unique_ptr<campion::machine_scheduling::IntervalInstance>>(std::unique_ptr<campion::machine_scheduling::IntervalInstance>(campion::machine_scheduling::IntervalInstance::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::IntervalInstance>, campion::machine_scheduling::IntervalError>(campion::diplomat::Err<campion::machine_scheduling::IntervalError>(campion::machine_scheduling::IntervalError::FromFFI(result.err)));
}

inline const campion::machine_scheduling::capi::IntervalInstanceBuilder* campion::machine_scheduling::IntervalInstanceBuilder::AsFFI() const {
    return reinterpret_cast<const campion::machine_scheduling::capi::IntervalInstanceBuilder*>(this);
}

inline campion::machine_scheduling::capi::IntervalInstanceBuilder* campion::machine_scheduling::IntervalInstanceBuilder::AsFFI() {
    return reinterpret_cast<campion::machine_scheduling::capi::IntervalInstanceBuilder*>(this);
}

inline const campion::machine_scheduling::IntervalInstanceBuilder* campion::machine_scheduling::IntervalInstanceBuilder::FromFFI(const campion::machine_scheduling::capi::IntervalInstanceBuilder* ptr) {
    return reinterpret_cast<const campion::machine_scheduling::IntervalInstanceBuilder*>(ptr);
}

inline campion::machine_scheduling::IntervalInstanceBuilder* campion::machine_scheduling::IntervalInstanceBuilder::FromFFI(campion::machine_scheduling::capi::IntervalInstanceBuilder* ptr) {
    return reinterpret_cast<campion::machine_scheduling::IntervalInstanceBuilder*>(ptr);
}

inline void campion::machine_scheduling::IntervalInstanceBuilder::operator delete(void* ptr) {
    campion::machine_scheduling::capi::campion_machine_scheduling_IntervalInstanceBuilder_destroy(reinterpret_cast<campion::machine_scheduling::capi::IntervalInstanceBuilder*>(ptr));
}


#endif // CAMPION_machine_scheduling_IntervalInstanceBuilder_HPP
