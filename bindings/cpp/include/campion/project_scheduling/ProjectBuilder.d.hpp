#ifndef CAMPION_project_scheduling_ProjectBuilder_D_HPP
#define CAMPION_project_scheduling_ProjectBuilder_D_HPP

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
namespace capi { struct Project; }
class Project;
namespace capi { struct ProjectBuilder; }
class ProjectBuilder;
class BuildError;
} // namespace project_scheduling
} // namespace campion



namespace campion::project_scheduling {
namespace capi {
    struct ProjectBuilder;
} // namespace capi
} // namespace

namespace campion::project_scheduling {
/**
 * Collects the resources, activities, demands, precedences and deadline of a
 * project, checking each as it arrives. Ids count up from zero in the order of
 * addition.
 */
class ProjectBuilder {
public:

  inline static std::unique_ptr<campion::project_scheduling::ProjectBuilder> create();

  /**
   * Adds a renewable resource with `capacity` units, and returns its id.
   */
  inline campion::diplomat::result<size_t, campion::project_scheduling::BuildError> add_resource(int64_t capacity);

  /**
   * Adds an activity of `duration`, and returns its id.
   */
  inline campion::diplomat::result<size_t, campion::project_scheduling::BuildError> add_activity(int64_t duration);

  /**
   * Sets how many units of `resource` the activity holds while it runs.
   */
  inline campion::diplomat::result<std::monostate, campion::project_scheduling::BuildError> set_demand(size_t activity, size_t resource, int64_t demand);

  /**
   * Adds "`second` starts at least `lag` after `first` starts", and returns its
   * id.
   */
  inline campion::diplomat::result<size_t, campion::project_scheduling::BuildError> add_precedence(size_t first, size_t second, int64_t lag);

  /**
   * Adds "`second` starts at most `max_lag` after `first` starts", which is the
   * precedence from `second` to `first` with lag `-max_lag`, and returns its id.
   */
  inline campion::diplomat::result<size_t, campion::project_scheduling::BuildError> add_maximum_lag(size_t first, size_t second, int64_t max_lag);

  /**
   * Sets the time by which every activity must finish.
   */
  inline campion::diplomat::result<std::monostate, campion::project_scheduling::BuildError> set_deadline(int64_t deadline);

  /**
   * Returns the project and leaves this builder empty, even on failure.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::project_scheduling::Project>, campion::project_scheduling::BuildError> build();

    inline const campion::project_scheduling::capi::ProjectBuilder* AsFFI() const;
    inline campion::project_scheduling::capi::ProjectBuilder* AsFFI();
    inline static const campion::project_scheduling::ProjectBuilder* FromFFI(const campion::project_scheduling::capi::ProjectBuilder* ptr);
    inline static campion::project_scheduling::ProjectBuilder* FromFFI(campion::project_scheduling::capi::ProjectBuilder* ptr);
    inline static void operator delete(void* ptr);
private:
    ProjectBuilder() = delete;
    ProjectBuilder(const campion::project_scheduling::ProjectBuilder&) = delete;
    ProjectBuilder(campion::project_scheduling::ProjectBuilder&&) noexcept = delete;
    ProjectBuilder operator=(const campion::project_scheduling::ProjectBuilder&) = delete;
    ProjectBuilder operator=(campion::project_scheduling::ProjectBuilder&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_project_scheduling_ProjectBuilder_D_HPP
