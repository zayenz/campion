#ifndef CAMPION_stable_matching_TwoSided_D_HPP
#define CAMPION_stable_matching_TwoSided_D_HPP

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
namespace capi { struct TwoSided; }
class TwoSided;
class ReadError;
} // namespace stable_matching
} // namespace campion



namespace campion::stable_matching {
namespace capi {
    struct TwoSided;
} // namespace capi
} // namespace

namespace campion::stable_matching {
/**
 * A two-sided instance: stable marriage, or hospitals/residents when some receiver
 * has a capacity above one. It never changes once it is built.
 */
class TwoSided {
public:

  /**
   * Reads a `marriage` or `hospitals` file from its bytes.
   */
  inline static campion::diplomat::result<std::unique_ptr<campion::stable_matching::TwoSided>, campion::stable_matching::ReadError> read(campion::diplomat::span<const uint8_t> input);

  inline uint32_t proposer_count() const;

  inline uint32_t receiver_count() const;

    inline const campion::stable_matching::capi::TwoSided* AsFFI() const;
    inline campion::stable_matching::capi::TwoSided* AsFFI();
    inline static const campion::stable_matching::TwoSided* FromFFI(const campion::stable_matching::capi::TwoSided* ptr);
    inline static campion::stable_matching::TwoSided* FromFFI(campion::stable_matching::capi::TwoSided* ptr);
    inline static void operator delete(void* ptr);
private:
    TwoSided() = delete;
    TwoSided(const campion::stable_matching::TwoSided&) = delete;
    TwoSided(campion::stable_matching::TwoSided&&) noexcept = delete;
    TwoSided operator=(const campion::stable_matching::TwoSided&) = delete;
    TwoSided operator=(campion::stable_matching::TwoSided&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_stable_matching_TwoSided_D_HPP
