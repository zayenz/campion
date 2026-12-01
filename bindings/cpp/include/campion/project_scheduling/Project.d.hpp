#ifndef CAMPION_project_scheduling_Project_D_HPP
#define CAMPION_project_scheduling_Project_D_HPP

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
class ReadError;
} // namespace project_scheduling
} // namespace campion



namespace campion::project_scheduling {
namespace capi {
    struct Project;
} // namespace capi
} // namespace

namespace campion::project_scheduling {
/**
 * A checked project. It never changes once it is built.
 */
class Project {
public:

  /**
   * Reads a project in Campion's native project format from the file's bytes.
   */
  inline static campion::diplomat::result<std::unique_ptr<campion::project_scheduling::Project>, campion::project_scheduling::ReadError> read(campion::diplomat::span<const uint8_t> input);

  /**
   * Reads a PSPLIB single-mode `.sm` file from its bytes.
   */
  inline static campion::diplomat::result<std::unique_ptr<campion::project_scheduling::Project>, campion::project_scheduling::ReadError> read_psplib(campion::diplomat::span<const uint8_t> input);

  /**
   * Reads an RCPSP/max file in the ProGen/max layout from its bytes.
   */
  inline static campion::diplomat::result<std::unique_ptr<campion::project_scheduling::Project>, campion::project_scheduling::ReadError> read_rcpsp_max(campion::diplomat::span<const uint8_t> input);

  inline size_t activity_count() const;

  inline size_t precedence_count() const;

  inline size_t resource_count() const;

  /**
   * The time by which every activity must finish, if the project has one.
   */
  inline std::optional<int64_t> deadline() const;

  /**
   * Whether both projects have the same activities, precedences, resources and
   * deadline, with the same ids.
   */
  inline bool equals(const campion::project_scheduling::Project& other) const;

    inline const campion::project_scheduling::capi::Project* AsFFI() const;
    inline campion::project_scheduling::capi::Project* AsFFI();
    inline static const campion::project_scheduling::Project* FromFFI(const campion::project_scheduling::capi::Project* ptr);
    inline static campion::project_scheduling::Project* FromFFI(campion::project_scheduling::capi::Project* ptr);
    inline static void operator delete(void* ptr);
private:
    Project() = delete;
    Project(const campion::project_scheduling::Project&) = delete;
    Project(campion::project_scheduling::Project&&) noexcept = delete;
    Project operator=(const campion::project_scheduling::Project&) = delete;
    Project operator=(campion::project_scheduling::Project&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_project_scheduling_Project_D_HPP
