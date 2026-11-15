#ifndef CAMPION_stable_matching_RoommatesBuilder_D_HPP
#define CAMPION_stable_matching_RoommatesBuilder_D_HPP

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
namespace capi { struct RoommatesBuilder; }
class RoommatesBuilder;
class ModelError;
} // namespace stable_matching
} // namespace campion



namespace campion::stable_matching {
namespace capi {
    struct RoommatesBuilder;
} // namespace capi
} // namespace

namespace campion::stable_matching {
/**
 * Collects the lists of a roommates instance, each agent's list of other agents,
 * best first. An instance has weights, one per acceptable pair, when some agent was
 * added with them, and then every agent needs them.
 */
class RoommatesBuilder {
public:

  inline static std::unique_ptr<campion::stable_matching::RoommatesBuilder> create();

  /**
   * Adds an agent that accepts `agents`, and returns its id.
   */
  inline uint32_t add_agent(campion::diplomat::span<const uint32_t> agents);

  /**
   * Adds an agent that accepts `agents`, with a weight per agent, and returns its
   * id. Both agents of a pair must give it the same weight.
   */
  inline uint32_t add_weighted_agent(campion::diplomat::span<const uint32_t> agents, campion::diplomat::span<const int64_t> weights);

  /**
   * Returns the instance and leaves this builder empty, even on failure.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::stable_matching::Roommates>, campion::stable_matching::ModelError> build();

    inline const campion::stable_matching::capi::RoommatesBuilder* AsFFI() const;
    inline campion::stable_matching::capi::RoommatesBuilder* AsFFI();
    inline static const campion::stable_matching::RoommatesBuilder* FromFFI(const campion::stable_matching::capi::RoommatesBuilder* ptr);
    inline static campion::stable_matching::RoommatesBuilder* FromFFI(campion::stable_matching::capi::RoommatesBuilder* ptr);
    inline static void operator delete(void* ptr);
private:
    RoommatesBuilder() = delete;
    RoommatesBuilder(const campion::stable_matching::RoommatesBuilder&) = delete;
    RoommatesBuilder(campion::stable_matching::RoommatesBuilder&&) noexcept = delete;
    RoommatesBuilder operator=(const campion::stable_matching::RoommatesBuilder&) = delete;
    RoommatesBuilder operator=(campion::stable_matching::RoommatesBuilder&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_stable_matching_RoommatesBuilder_D_HPP
