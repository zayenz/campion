#ifndef CAMPION_machine_scheduling_InstanceBuilder_D_HPP
#define CAMPION_machine_scheduling_InstanceBuilder_D_HPP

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
namespace machine_scheduling {
namespace capi { struct Instance; }
class Instance;
namespace capi { struct InstanceBuilder; }
class InstanceBuilder;
class BuildError;
class Objective;
} // namespace machine_scheduling
} // namespace campion



namespace campion::machine_scheduling {
namespace capi {
    struct InstanceBuilder;
} // namespace capi
} // namespace

namespace campion::machine_scheduling {
/**
 * Collects the jobs, release dates, due dates, weights, step costs and precedences of
 * an instance on fixed machines with a fixed objective, checking each as it arrives.
 * Job ids count up from zero in the order of addition.
 */
class InstanceBuilder {
public:

  /**
   * Starts an instance on one machine.
   */
  inline static std::unique_ptr<campion::machine_scheduling::InstanceBuilder> single(campion::machine_scheduling::Objective objective);

  /**
   * Starts an instance on `count` identical machines.
   */
  inline static std::unique_ptr<campion::machine_scheduling::InstanceBuilder> identical(size_t count, campion::machine_scheduling::Objective objective);

  /**
   * Starts an instance on uniform machines, one per speed, on which job j takes
   * ⌈p_j / s_i⌉ on the machine of speed s_i.
   */
  inline static std::unique_ptr<campion::machine_scheduling::InstanceBuilder> uniform(campion::diplomat::span<const int64_t> speeds, campion::machine_scheduling::Objective objective);

  /**
   * Starts an instance on `count` unrelated machines, whose jobs
   * `add_unrelated_job` adds.
   */
  inline static std::unique_ptr<campion::machine_scheduling::InstanceBuilder> unrelated(size_t count, campion::machine_scheduling::Objective objective);

  /**
   * Adds a job of `processing_time` on one, identical or uniform machines, and
   * returns its id.
   */
  inline campion::diplomat::result<size_t, campion::machine_scheduling::BuildError> add_job(int64_t processing_time);

  /**
   * Adds a job with one processing time per unrelated machine, and returns its id.
   */
  inline campion::diplomat::result<size_t, campion::machine_scheduling::BuildError> add_unrelated_job(campion::diplomat::span<const int64_t> processing_times);

  inline campion::diplomat::result<std::monostate, campion::machine_scheduling::BuildError> set_release_date(size_t job, int64_t release_date);

  inline campion::diplomat::result<std::monostate, campion::machine_scheduling::BuildError> set_due_date(size_t job, int64_t due_date);

  inline campion::diplomat::result<std::monostate, campion::machine_scheduling::BuildError> set_weight(size_t job, int64_t weight);

  /**
   * Gives `job` the step cost function whose breakpoint k costs `costs[k]` from
   * `times[k]` on.
   */
  inline campion::diplomat::result<std::monostate, campion::machine_scheduling::BuildError> set_step_cost(size_t job, campion::diplomat::span<const int64_t> times, campion::diplomat::span<const int64_t> costs);

  /**
   * Adds "`after` starts no earlier than `before` completes".
   */
  inline campion::diplomat::result<std::monostate, campion::machine_scheduling::BuildError> add_precedence(size_t before, size_t after);

  /**
   * Lets every job run in several pieces, on one or identical machines.
   */
  inline void allow_preemption();

  /**
   * Returns the instance and leaves this builder without jobs on the same machines
   * and objective, even on failure.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Instance>, campion::machine_scheduling::BuildError> build();

    inline const campion::machine_scheduling::capi::InstanceBuilder* AsFFI() const;
    inline campion::machine_scheduling::capi::InstanceBuilder* AsFFI();
    inline static const campion::machine_scheduling::InstanceBuilder* FromFFI(const campion::machine_scheduling::capi::InstanceBuilder* ptr);
    inline static campion::machine_scheduling::InstanceBuilder* FromFFI(campion::machine_scheduling::capi::InstanceBuilder* ptr);
    inline static void operator delete(void* ptr);
private:
    InstanceBuilder() = delete;
    InstanceBuilder(const campion::machine_scheduling::InstanceBuilder&) = delete;
    InstanceBuilder(campion::machine_scheduling::InstanceBuilder&&) noexcept = delete;
    InstanceBuilder operator=(const campion::machine_scheduling::InstanceBuilder&) = delete;
    InstanceBuilder operator=(campion::machine_scheduling::InstanceBuilder&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_machine_scheduling_InstanceBuilder_D_HPP
