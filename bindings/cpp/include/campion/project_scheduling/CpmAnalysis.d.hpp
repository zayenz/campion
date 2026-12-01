#ifndef CAMPION_project_scheduling_CpmAnalysis_D_HPP
#define CAMPION_project_scheduling_CpmAnalysis_D_HPP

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
namespace project_scheduling {
namespace capi { struct CriticalPath; }
class CriticalPath;
} // namespace project_scheduling
} // namespace campion



namespace campion::project_scheduling {
namespace capi {
    struct CpmAnalysis;
} // namespace capi
} // namespace

namespace campion::project_scheduling {
/**
 * The critical path method's analysis of a project. The per-activity values are in
 * id order.
 */
class CpmAnalysis {
public:

  /**
   * The largest earliest finish, or 0 without activities.
   */
  inline int64_t duration() const;

  inline campion::diplomat::span<const int64_t> earliest_starts() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Each activity's latest start against the deadline, or against the duration
   * if the project has no deadline.
   */
  inline campion::diplomat::span<const int64_t> latest_starts() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Each activity's latest start minus its earliest start.
   */
  inline campion::diplomat::span<const int64_t> slacks() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * A critical path, or none for a project without activities.
   */
  inline campion::diplomat::maybe_null<const campion::project_scheduling::CriticalPath*> critical_path() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::project_scheduling::capi::CpmAnalysis* AsFFI() const;
    inline campion::project_scheduling::capi::CpmAnalysis* AsFFI();
    inline static const campion::project_scheduling::CpmAnalysis* FromFFI(const campion::project_scheduling::capi::CpmAnalysis* ptr);
    inline static campion::project_scheduling::CpmAnalysis* FromFFI(campion::project_scheduling::capi::CpmAnalysis* ptr);
    inline static void operator delete(void* ptr);
private:
    CpmAnalysis() = delete;
    CpmAnalysis(const campion::project_scheduling::CpmAnalysis&) = delete;
    CpmAnalysis(campion::project_scheduling::CpmAnalysis&&) noexcept = delete;
    CpmAnalysis operator=(const campion::project_scheduling::CpmAnalysis&) = delete;
    CpmAnalysis operator=(campion::project_scheduling::CpmAnalysis&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_project_scheduling_CpmAnalysis_D_HPP
