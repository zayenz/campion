#ifndef CAMPION_project_scheduling_CriticalPath_D_HPP
#define CAMPION_project_scheduling_CriticalPath_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::project_scheduling {
namespace capi {
    struct CriticalPath;
} // namespace capi
} // namespace

namespace campion::project_scheduling {
/**
 * A chain of precedences, each tight under the earliest starts, from `first`, which
 * starts at 0, to an activity that finishes at the project duration.
 */
class CriticalPath {
public:

  /**
   * The activity that starts the chain.
   */
  inline size_t first() const;

  /**
   * The precedences in chain order: the first leaves `first`, and each later one
   * leaves the activity that the one before it enters.
   */
  inline campion::diplomat::span<const size_t> precedences() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::project_scheduling::capi::CriticalPath* AsFFI() const;
    inline campion::project_scheduling::capi::CriticalPath* AsFFI();
    inline static const campion::project_scheduling::CriticalPath* FromFFI(const campion::project_scheduling::capi::CriticalPath* ptr);
    inline static campion::project_scheduling::CriticalPath* FromFFI(campion::project_scheduling::capi::CriticalPath* ptr);
    inline static void operator delete(void* ptr);
private:
    CriticalPath() = delete;
    CriticalPath(const campion::project_scheduling::CriticalPath&) = delete;
    CriticalPath(campion::project_scheduling::CriticalPath&&) noexcept = delete;
    CriticalPath operator=(const campion::project_scheduling::CriticalPath&) = delete;
    CriticalPath operator=(campion::project_scheduling::CriticalPath&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_project_scheduling_CriticalPath_D_HPP
