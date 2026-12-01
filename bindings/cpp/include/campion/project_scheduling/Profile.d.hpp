#ifndef CAMPION_project_scheduling_Profile_D_HPP
#define CAMPION_project_scheduling_Profile_D_HPP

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
namespace capi { struct Profile; }
class Profile;
class ProfileError;
} // namespace project_scheduling
} // namespace campion



namespace campion::project_scheduling {
namespace capi {
    struct Profile;
} // namespace capi
} // namespace

namespace campion::project_scheduling {
/**
 * The timetable of one renewable resource: the load that placed activities put on it
 * over time. An activity placed at start S with duration p holds its demand over
 * [S, S + p). The profile does not check placements against the capacity, so a
 * caller may overload it on purpose. Once its buffer has grown to the number of
 * placements, `reset` and the same placements again allocate nothing.
 *
 * Starts and durations have magnitudes of 2^61 at most, durations and demands are
 * not negative, and the demands placed and the one placed or asked about add up to
 * `INT64_MAX` at most, so no sum overflows. A refused call leaves the profile as it was.
 */
class Profile {
public:

  /**
   * Creates an empty profile of a resource with `capacity` units.
   */
  inline static campion::diplomat::result<std::unique_ptr<campion::project_scheduling::Profile>, campion::project_scheduling::ProfileError> create(int64_t capacity);

  /**
   * Empties the profile and gives it `capacity`, keeping its buffer.
   */
  inline campion::diplomat::result<std::monostate, campion::project_scheduling::ProfileError> reset(int64_t capacity);

  inline int64_t capacity() const;

  inline int64_t load_at(int64_t time) const;

  /**
   * Places an activity that holds `demand` units from `start` for `duration`.
   */
  inline campion::diplomat::result<std::monostate, campion::project_scheduling::ProfileError> add(int64_t start, int64_t duration, int64_t demand);

  /**
   * The earliest start from `from` on at which an activity of `duration` and
   * `demand` keeps the load within the capacity throughout, or none if `demand` is
   * above the capacity. An activity of duration zero or demand zero fits at `from`.
   */
  inline campion::diplomat::result<std::optional<int64_t>, campion::project_scheduling::ProfileError> earliest_fit(int64_t from, int64_t duration, int64_t demand) const;

  /**
   * Whether an activity of `duration` and `demand` that starts at `start` keeps the
   * load within the capacity throughout.
   */
  inline campion::diplomat::result<bool, campion::project_scheduling::ProfileError> fits(int64_t start, int64_t duration, int64_t demand) const;

    inline const campion::project_scheduling::capi::Profile* AsFFI() const;
    inline campion::project_scheduling::capi::Profile* AsFFI();
    inline static const campion::project_scheduling::Profile* FromFFI(const campion::project_scheduling::capi::Profile* ptr);
    inline static campion::project_scheduling::Profile* FromFFI(campion::project_scheduling::capi::Profile* ptr);
    inline static void operator delete(void* ptr);
private:
    Profile() = delete;
    Profile(const campion::project_scheduling::Profile&) = delete;
    Profile(campion::project_scheduling::Profile&&) noexcept = delete;
    Profile operator=(const campion::project_scheduling::Profile&) = delete;
    Profile operator=(campion::project_scheduling::Profile&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_project_scheduling_Profile_D_HPP
