#ifndef CAMPION_free_functions_HPP
#define CAMPION_free_functions_HPP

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

    void campion_version(campion::diplomat::capi::DiplomatWrite* write);

    } // extern "C"
} // namespace capi
} // namespace

namespace campion {

inline std::string version() {
    std::string output;
    campion::diplomat::capi::DiplomatWrite write = campion::diplomat::WriteFromString(output);
    campion::capi::campion_version(&write);
    return output;
}
template<typename W>
inline void version_write(W& writeable) {
    campion::diplomat::capi::DiplomatWrite write = campion::diplomat::WriteTrait<W>::Construct(writeable);
    campion::capi::campion_version(&write);
}

} // namespace
#endif // CAMPION_free_functions_HPP
