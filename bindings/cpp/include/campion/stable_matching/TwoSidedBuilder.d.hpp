#ifndef CAMPION_stable_matching_TwoSidedBuilder_D_HPP
#define CAMPION_stable_matching_TwoSidedBuilder_D_HPP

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
namespace capi { struct TwoSidedBuilder; }
class TwoSidedBuilder;
class ModelError;
} // namespace stable_matching
} // namespace campion



namespace campion::stable_matching {
namespace capi {
    struct TwoSidedBuilder;
} // namespace capi
} // namespace

namespace campion::stable_matching {
/**
 * Collects the lists of a two-sided instance: each proposer's list of receivers
 * and each receiver's list of proposers, best first, and a capacity per receiver.
 * An instance has weights, one per acceptable pair, when some proposer was added
 * with them, and then every proposer needs them.
 */
class TwoSidedBuilder {
public:

  inline static std::unique_ptr<campion::stable_matching::TwoSidedBuilder> create();

  /**
   * Adds a proposer that accepts `receivers`, and returns its id.
   */
  inline uint32_t add_proposer(campion::diplomat::span<const uint32_t> receivers);

  /**
   * Adds a proposer that accepts `receivers`, with a weight per receiver, and
   * returns its id.
   */
  inline uint32_t add_weighted_proposer(campion::diplomat::span<const uint32_t> receivers, campion::diplomat::span<const int64_t> weights);

  /**
   * Adds a receiver that accepts `proposers` and takes up to `capacity` of them,
   * and returns its id.
   */
  inline uint32_t add_receiver(campion::diplomat::span<const uint32_t> proposers, uint32_t capacity);

  /**
   * Returns the instance and leaves this builder empty, even on failure.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::stable_matching::TwoSided>, campion::stable_matching::ModelError> build();

    inline const campion::stable_matching::capi::TwoSidedBuilder* AsFFI() const;
    inline campion::stable_matching::capi::TwoSidedBuilder* AsFFI();
    inline static const campion::stable_matching::TwoSidedBuilder* FromFFI(const campion::stable_matching::capi::TwoSidedBuilder* ptr);
    inline static campion::stable_matching::TwoSidedBuilder* FromFFI(campion::stable_matching::capi::TwoSidedBuilder* ptr);
    inline static void operator delete(void* ptr);
private:
    TwoSidedBuilder() = delete;
    TwoSidedBuilder(const campion::stable_matching::TwoSidedBuilder&) = delete;
    TwoSidedBuilder(campion::stable_matching::TwoSidedBuilder&&) noexcept = delete;
    TwoSidedBuilder operator=(const campion::stable_matching::TwoSidedBuilder&) = delete;
    TwoSidedBuilder operator=(campion::stable_matching::TwoSidedBuilder&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_stable_matching_TwoSidedBuilder_D_HPP
