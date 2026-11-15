#ifndef CAMPION_stable_matching_Roommates_D_HPP
#define CAMPION_stable_matching_Roommates_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
namespace campion {
namespace stable_matching {
namespace capi { struct Roommates; }
class Roommates;
class ReadError;
} // namespace stable_matching
} // namespace campion



namespace campion::stable_matching {
namespace capi {
    struct Roommates;
} // namespace capi
} // namespace

namespace campion::stable_matching {
/**
 * A stable roommates instance, where one set of agents rank each other. It never
 * changes once it is built.
 */
class Roommates {
public:

  /**
   * Reads a `roommates` file from its bytes.
   */
  inline static campion::diplomat::result<std::unique_ptr<campion::stable_matching::Roommates>, campion::stable_matching::ReadError> read(campion::diplomat::span<const uint8_t> input);

  inline uint32_t agent_count() const;

    inline const campion::stable_matching::capi::Roommates* AsFFI() const;
    inline campion::stable_matching::capi::Roommates* AsFFI();
    inline static const campion::stable_matching::Roommates* FromFFI(const campion::stable_matching::capi::Roommates* ptr);
    inline static campion::stable_matching::Roommates* FromFFI(campion::stable_matching::capi::Roommates* ptr);
    inline static void operator delete(void* ptr);
private:
    Roommates() = delete;
    Roommates(const campion::stable_matching::Roommates&) = delete;
    Roommates(campion::stable_matching::Roommates&&) noexcept = delete;
    Roommates operator=(const campion::stable_matching::Roommates&) = delete;
    Roommates operator=(campion::stable_matching::Roommates&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_stable_matching_Roommates_D_HPP
