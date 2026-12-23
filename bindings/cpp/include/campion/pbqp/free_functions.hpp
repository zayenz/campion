#ifndef CAMPION_pbqp_free_functions_HPP
#define CAMPION_pbqp_free_functions_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../Cancellation.hpp"
#include "../diplomat_runtime.hpp"
#include "Assumption.hpp"
#include "Config.hpp"
#include "ExactConfig.hpp"
#include "Float64Graph.hpp"
#include "Float64Result.hpp"
#include "Int64Graph.hpp"
#include "Int64Result.hpp"
#include "LocalSearchSeed.hpp"
#include "ParallelHbfs.hpp"
#include "SolveError.hpp"


namespace campion::pbqp {
namespace capi {
    extern "C" {
    typedef struct DiplomatCallback_campion_pbqp_solve_exact_float64_on_solution {
        const void* data;
        void (*run_callback)(const void*, double, campion::diplomat::capi::DiplomatU64View );
        void (*destructor)(const void*);
    } DiplomatCallback_campion_pbqp_solve_exact_float64_on_solution;
    typedef struct DiplomatCallback_campion_pbqp_solve_exact_float64_on_bound {
        const void* data;
        void (*run_callback)(const void*, double );
        void (*destructor)(const void*);
    } DiplomatCallback_campion_pbqp_solve_exact_float64_on_bound;
    typedef struct DiplomatCallback_campion_pbqp_solve_exact_int64_on_solution {
        const void* data;
        void (*run_callback)(const void*, int64_t, campion::diplomat::capi::DiplomatU64View );
        void (*destructor)(const void*);
    } DiplomatCallback_campion_pbqp_solve_exact_int64_on_solution;
    typedef struct DiplomatCallback_campion_pbqp_solve_exact_int64_on_bound {
        const void* data;
        void (*run_callback)(const void*, int64_t );
        void (*destructor)(const void*);
    } DiplomatCallback_campion_pbqp_solve_exact_int64_on_bound;
    typedef struct DiplomatCallback_campion_pbqp_solve_exact_with_cancellation_float64_on_solution {
        const void* data;
        void (*run_callback)(const void*, double, campion::diplomat::capi::DiplomatU64View );
        void (*destructor)(const void*);
    } DiplomatCallback_campion_pbqp_solve_exact_with_cancellation_float64_on_solution;
    typedef struct DiplomatCallback_campion_pbqp_solve_exact_with_cancellation_float64_on_bound {
        const void* data;
        void (*run_callback)(const void*, double );
        void (*destructor)(const void*);
    } DiplomatCallback_campion_pbqp_solve_exact_with_cancellation_float64_on_bound;
    typedef struct DiplomatCallback_campion_pbqp_solve_exact_with_cancellation_int64_on_solution {
        const void* data;
        void (*run_callback)(const void*, int64_t, campion::diplomat::capi::DiplomatU64View );
        void (*destructor)(const void*);
    } DiplomatCallback_campion_pbqp_solve_exact_with_cancellation_int64_on_solution;
    typedef struct DiplomatCallback_campion_pbqp_solve_exact_with_cancellation_int64_on_bound {
        const void* data;
        void (*run_callback)(const void*, int64_t );
        void (*destructor)(const void*);
    } DiplomatCallback_campion_pbqp_solve_exact_with_cancellation_int64_on_bound;
    typedef struct DiplomatCallback_campion_pbqp_solve_exact_with_config_float64_on_solution {
        const void* data;
        void (*run_callback)(const void*, double, campion::diplomat::capi::DiplomatU64View );
        void (*destructor)(const void*);
    } DiplomatCallback_campion_pbqp_solve_exact_with_config_float64_on_solution;
    typedef struct DiplomatCallback_campion_pbqp_solve_exact_with_config_float64_on_bound {
        const void* data;
        void (*run_callback)(const void*, double );
        void (*destructor)(const void*);
    } DiplomatCallback_campion_pbqp_solve_exact_with_config_float64_on_bound;
    typedef struct DiplomatCallback_campion_pbqp_solve_exact_with_config_int64_on_solution {
        const void* data;
        void (*run_callback)(const void*, int64_t, campion::diplomat::capi::DiplomatU64View );
        void (*destructor)(const void*);
    } DiplomatCallback_campion_pbqp_solve_exact_with_config_int64_on_solution;
    typedef struct DiplomatCallback_campion_pbqp_solve_exact_with_config_int64_on_bound {
        const void* data;
        void (*run_callback)(const void*, int64_t );
        void (*destructor)(const void*);
    } DiplomatCallback_campion_pbqp_solve_exact_with_config_int64_on_bound;
    typedef struct DiplomatCallback_campion_pbqp_solve_exact_with_local_search_float64_on_solution {
        const void* data;
        void (*run_callback)(const void*, double, campion::diplomat::capi::DiplomatU64View );
        void (*destructor)(const void*);
    } DiplomatCallback_campion_pbqp_solve_exact_with_local_search_float64_on_solution;
    typedef struct DiplomatCallback_campion_pbqp_solve_exact_with_local_search_float64_on_bound {
        const void* data;
        void (*run_callback)(const void*, double );
        void (*destructor)(const void*);
    } DiplomatCallback_campion_pbqp_solve_exact_with_local_search_float64_on_bound;
    typedef struct DiplomatCallback_campion_pbqp_solve_exact_with_local_search_int64_on_solution {
        const void* data;
        void (*run_callback)(const void*, int64_t, campion::diplomat::capi::DiplomatU64View );
        void (*destructor)(const void*);
    } DiplomatCallback_campion_pbqp_solve_exact_with_local_search_int64_on_solution;
    typedef struct DiplomatCallback_campion_pbqp_solve_exact_with_local_search_int64_on_bound {
        const void* data;
        void (*run_callback)(const void*, int64_t );
        void (*destructor)(const void*);
    } DiplomatCallback_campion_pbqp_solve_exact_with_local_search_int64_on_bound;
    typedef struct DiplomatCallback_campion_pbqp_solve_exact_with_parallel_hbfs_float64_on_solution {
        const void* data;
        void (*run_callback)(const void*, double, campion::diplomat::capi::DiplomatU64View );
        void (*destructor)(const void*);
    } DiplomatCallback_campion_pbqp_solve_exact_with_parallel_hbfs_float64_on_solution;
    typedef struct DiplomatCallback_campion_pbqp_solve_exact_with_parallel_hbfs_float64_on_bound {
        const void* data;
        void (*run_callback)(const void*, double );
        void (*destructor)(const void*);
    } DiplomatCallback_campion_pbqp_solve_exact_with_parallel_hbfs_float64_on_bound;
    typedef struct DiplomatCallback_campion_pbqp_solve_exact_with_parallel_hbfs_int64_on_solution {
        const void* data;
        void (*run_callback)(const void*, int64_t, campion::diplomat::capi::DiplomatU64View );
        void (*destructor)(const void*);
    } DiplomatCallback_campion_pbqp_solve_exact_with_parallel_hbfs_int64_on_solution;
    typedef struct DiplomatCallback_campion_pbqp_solve_exact_with_parallel_hbfs_int64_on_bound {
        const void* data;
        void (*run_callback)(const void*, int64_t );
        void (*destructor)(const void*);
    } DiplomatCallback_campion_pbqp_solve_exact_with_parallel_hbfs_int64_on_bound;

    typedef struct campion_pbqp_solve_exact_float64_result {union {campion::pbqp::capi::Float64Result* ok; campion::pbqp::capi::SolveError err;}; bool is_ok;} campion_pbqp_solve_exact_float64_result;
    campion_pbqp_solve_exact_float64_result campion_pbqp_solve_exact_float64(const campion::pbqp::capi::Float64Graph* graph, campion::diplomat::capi::OptionF64 time_limit, campion::pbqp::capi::DiplomatAssumptionView assumptions, campion::diplomat::capi::OptionUsizeView warm_start, DiplomatCallback_campion_pbqp_solve_exact_float64_on_solution on_solution_cb_wrap, DiplomatCallback_campion_pbqp_solve_exact_float64_on_bound on_bound_cb_wrap);

    typedef struct campion_pbqp_solve_exact_int64_result {union {campion::pbqp::capi::Int64Result* ok; campion::pbqp::capi::SolveError err;}; bool is_ok;} campion_pbqp_solve_exact_int64_result;
    campion_pbqp_solve_exact_int64_result campion_pbqp_solve_exact_int64(const campion::pbqp::capi::Int64Graph* graph, campion::diplomat::capi::OptionF64 time_limit, campion::pbqp::capi::DiplomatAssumptionView assumptions, campion::diplomat::capi::OptionUsizeView warm_start, DiplomatCallback_campion_pbqp_solve_exact_int64_on_solution on_solution_cb_wrap, DiplomatCallback_campion_pbqp_solve_exact_int64_on_bound on_bound_cb_wrap);

    typedef struct campion_pbqp_solve_exact_with_cancellation_float64_result {union {campion::pbqp::capi::Float64Result* ok; campion::pbqp::capi::SolveError err;}; bool is_ok;} campion_pbqp_solve_exact_with_cancellation_float64_result;
    campion_pbqp_solve_exact_with_cancellation_float64_result campion_pbqp_solve_exact_with_cancellation_float64(const campion::pbqp::capi::Float64Graph* graph, campion::pbqp::capi::ExactConfig config, const campion::capi::Cancellation* cancellation, campion::diplomat::capi::OptionF64 time_limit, campion::pbqp::capi::DiplomatAssumptionView assumptions, campion::diplomat::capi::OptionUsizeView warm_start, DiplomatCallback_campion_pbqp_solve_exact_with_cancellation_float64_on_solution on_solution_cb_wrap, DiplomatCallback_campion_pbqp_solve_exact_with_cancellation_float64_on_bound on_bound_cb_wrap);

    typedef struct campion_pbqp_solve_exact_with_cancellation_int64_result {union {campion::pbqp::capi::Int64Result* ok; campion::pbqp::capi::SolveError err;}; bool is_ok;} campion_pbqp_solve_exact_with_cancellation_int64_result;
    campion_pbqp_solve_exact_with_cancellation_int64_result campion_pbqp_solve_exact_with_cancellation_int64(const campion::pbqp::capi::Int64Graph* graph, campion::pbqp::capi::ExactConfig config, const campion::capi::Cancellation* cancellation, campion::diplomat::capi::OptionF64 time_limit, campion::pbqp::capi::DiplomatAssumptionView assumptions, campion::diplomat::capi::OptionUsizeView warm_start, DiplomatCallback_campion_pbqp_solve_exact_with_cancellation_int64_on_solution on_solution_cb_wrap, DiplomatCallback_campion_pbqp_solve_exact_with_cancellation_int64_on_bound on_bound_cb_wrap);

    typedef struct campion_pbqp_solve_exact_with_config_float64_result {union {campion::pbqp::capi::Float64Result* ok; campion::pbqp::capi::SolveError err;}; bool is_ok;} campion_pbqp_solve_exact_with_config_float64_result;
    campion_pbqp_solve_exact_with_config_float64_result campion_pbqp_solve_exact_with_config_float64(const campion::pbqp::capi::Float64Graph* graph, campion::pbqp::capi::ExactConfig config, campion::diplomat::capi::OptionF64 time_limit, campion::pbqp::capi::DiplomatAssumptionView assumptions, campion::diplomat::capi::OptionUsizeView warm_start, DiplomatCallback_campion_pbqp_solve_exact_with_config_float64_on_solution on_solution_cb_wrap, DiplomatCallback_campion_pbqp_solve_exact_with_config_float64_on_bound on_bound_cb_wrap);

    typedef struct campion_pbqp_solve_exact_with_config_int64_result {union {campion::pbqp::capi::Int64Result* ok; campion::pbqp::capi::SolveError err;}; bool is_ok;} campion_pbqp_solve_exact_with_config_int64_result;
    campion_pbqp_solve_exact_with_config_int64_result campion_pbqp_solve_exact_with_config_int64(const campion::pbqp::capi::Int64Graph* graph, campion::pbqp::capi::ExactConfig config, campion::diplomat::capi::OptionF64 time_limit, campion::pbqp::capi::DiplomatAssumptionView assumptions, campion::diplomat::capi::OptionUsizeView warm_start, DiplomatCallback_campion_pbqp_solve_exact_with_config_int64_on_solution on_solution_cb_wrap, DiplomatCallback_campion_pbqp_solve_exact_with_config_int64_on_bound on_bound_cb_wrap);

    typedef struct campion_pbqp_solve_exact_with_local_search_and_proof_float64_result {union {campion::pbqp::capi::Float64Result* ok; campion::pbqp::capi::SolveError err;}; bool is_ok;} campion_pbqp_solve_exact_with_local_search_and_proof_float64_result;
    campion_pbqp_solve_exact_with_local_search_and_proof_float64_result campion_pbqp_solve_exact_with_local_search_and_proof_float64(const campion::pbqp::capi::Float64Graph* graph, campion::pbqp::capi::LocalSearchSeed local_search, campion::diplomat::capi::OptionF64 time_limit, campion::pbqp::capi::DiplomatAssumptionView assumptions, campion::diplomat::capi::OptionUsizeView warm_start, campion::diplomat::capi::DiplomatStringView opb_path, campion::diplomat::capi::DiplomatStringView proof_path);

    typedef struct campion_pbqp_solve_exact_with_local_search_and_proof_int64_result {union {campion::pbqp::capi::Int64Result* ok; campion::pbqp::capi::SolveError err;}; bool is_ok;} campion_pbqp_solve_exact_with_local_search_and_proof_int64_result;
    campion_pbqp_solve_exact_with_local_search_and_proof_int64_result campion_pbqp_solve_exact_with_local_search_and_proof_int64(const campion::pbqp::capi::Int64Graph* graph, campion::pbqp::capi::LocalSearchSeed local_search, campion::diplomat::capi::OptionF64 time_limit, campion::pbqp::capi::DiplomatAssumptionView assumptions, campion::diplomat::capi::OptionUsizeView warm_start, campion::diplomat::capi::DiplomatStringView opb_path, campion::diplomat::capi::DiplomatStringView proof_path);

    typedef struct campion_pbqp_solve_exact_with_local_search_float64_result {union {campion::pbqp::capi::Float64Result* ok; campion::pbqp::capi::SolveError err;}; bool is_ok;} campion_pbqp_solve_exact_with_local_search_float64_result;
    campion_pbqp_solve_exact_with_local_search_float64_result campion_pbqp_solve_exact_with_local_search_float64(const campion::pbqp::capi::Float64Graph* graph, campion::pbqp::capi::LocalSearchSeed local_search, campion::diplomat::capi::OptionF64 time_limit, campion::pbqp::capi::DiplomatAssumptionView assumptions, campion::diplomat::capi::OptionUsizeView warm_start, DiplomatCallback_campion_pbqp_solve_exact_with_local_search_float64_on_solution on_solution_cb_wrap, DiplomatCallback_campion_pbqp_solve_exact_with_local_search_float64_on_bound on_bound_cb_wrap);

    typedef struct campion_pbqp_solve_exact_with_local_search_int64_result {union {campion::pbqp::capi::Int64Result* ok; campion::pbqp::capi::SolveError err;}; bool is_ok;} campion_pbqp_solve_exact_with_local_search_int64_result;
    campion_pbqp_solve_exact_with_local_search_int64_result campion_pbqp_solve_exact_with_local_search_int64(const campion::pbqp::capi::Int64Graph* graph, campion::pbqp::capi::LocalSearchSeed local_search, campion::diplomat::capi::OptionF64 time_limit, campion::pbqp::capi::DiplomatAssumptionView assumptions, campion::diplomat::capi::OptionUsizeView warm_start, DiplomatCallback_campion_pbqp_solve_exact_with_local_search_int64_on_solution on_solution_cb_wrap, DiplomatCallback_campion_pbqp_solve_exact_with_local_search_int64_on_bound on_bound_cb_wrap);

    typedef struct campion_pbqp_solve_exact_with_parallel_hbfs_float64_result {union {campion::pbqp::capi::Float64Result* ok; campion::pbqp::capi::SolveError err;}; bool is_ok;} campion_pbqp_solve_exact_with_parallel_hbfs_float64_result;
    campion_pbqp_solve_exact_with_parallel_hbfs_float64_result campion_pbqp_solve_exact_with_parallel_hbfs_float64(const campion::pbqp::capi::Float64Graph* graph, campion::pbqp::capi::ParallelHbfs parallel_hbfs, campion::diplomat::capi::OptionF64 time_limit, campion::pbqp::capi::DiplomatAssumptionView assumptions, campion::diplomat::capi::OptionUsizeView warm_start, DiplomatCallback_campion_pbqp_solve_exact_with_parallel_hbfs_float64_on_solution on_solution_cb_wrap, DiplomatCallback_campion_pbqp_solve_exact_with_parallel_hbfs_float64_on_bound on_bound_cb_wrap);

    typedef struct campion_pbqp_solve_exact_with_parallel_hbfs_int64_result {union {campion::pbqp::capi::Int64Result* ok; campion::pbqp::capi::SolveError err;}; bool is_ok;} campion_pbqp_solve_exact_with_parallel_hbfs_int64_result;
    campion_pbqp_solve_exact_with_parallel_hbfs_int64_result campion_pbqp_solve_exact_with_parallel_hbfs_int64(const campion::pbqp::capi::Int64Graph* graph, campion::pbqp::capi::ParallelHbfs parallel_hbfs, campion::diplomat::capi::OptionF64 time_limit, campion::pbqp::capi::DiplomatAssumptionView assumptions, campion::diplomat::capi::OptionUsizeView warm_start, DiplomatCallback_campion_pbqp_solve_exact_with_parallel_hbfs_int64_on_solution on_solution_cb_wrap, DiplomatCallback_campion_pbqp_solve_exact_with_parallel_hbfs_int64_on_bound on_bound_cb_wrap);

    typedef struct campion_pbqp_solve_exact_with_proof_float64_result {union {campion::pbqp::capi::Float64Result* ok; campion::pbqp::capi::SolveError err;}; bool is_ok;} campion_pbqp_solve_exact_with_proof_float64_result;
    campion_pbqp_solve_exact_with_proof_float64_result campion_pbqp_solve_exact_with_proof_float64(const campion::pbqp::capi::Float64Graph* graph, campion::pbqp::capi::ExactConfig config, campion::diplomat::capi::OptionF64 time_limit, campion::pbqp::capi::DiplomatAssumptionView assumptions, campion::diplomat::capi::OptionUsizeView warm_start, campion::diplomat::capi::DiplomatStringView opb_path, campion::diplomat::capi::DiplomatStringView proof_path);

    typedef struct campion_pbqp_solve_exact_with_proof_int64_result {union {campion::pbqp::capi::Int64Result* ok; campion::pbqp::capi::SolveError err;}; bool is_ok;} campion_pbqp_solve_exact_with_proof_int64_result;
    campion_pbqp_solve_exact_with_proof_int64_result campion_pbqp_solve_exact_with_proof_int64(const campion::pbqp::capi::Int64Graph* graph, campion::pbqp::capi::ExactConfig config, campion::diplomat::capi::OptionF64 time_limit, campion::pbqp::capi::DiplomatAssumptionView assumptions, campion::diplomat::capi::OptionUsizeView warm_start, campion::diplomat::capi::DiplomatStringView opb_path, campion::diplomat::capi::DiplomatStringView proof_path);

    typedef struct campion_pbqp_solve_float64_result {union {campion::pbqp::capi::Float64Result* ok; campion::pbqp::capi::SolveError err;}; bool is_ok;} campion_pbqp_solve_float64_result;
    campion_pbqp_solve_float64_result campion_pbqp_solve_float64(const campion::pbqp::capi::Float64Graph* graph, campion::pbqp::capi::Config config, campion::diplomat::capi::OptionF64 time_limit);

    typedef struct campion_pbqp_solve_fusion_float64_result {union {campion::pbqp::capi::Float64Result* ok; campion::pbqp::capi::SolveError err;}; bool is_ok;} campion_pbqp_solve_fusion_float64_result;
    campion_pbqp_solve_fusion_float64_result campion_pbqp_solve_fusion_float64(const campion::pbqp::capi::Float64Graph* graph, uint64_t seed, campion::diplomat::capi::OptionF64 time_limit, campion::diplomat::capi::OptionU64 node_limit);

    typedef struct campion_pbqp_solve_fusion_int64_result {union {campion::pbqp::capi::Int64Result* ok; campion::pbqp::capi::SolveError err;}; bool is_ok;} campion_pbqp_solve_fusion_int64_result;
    campion_pbqp_solve_fusion_int64_result campion_pbqp_solve_fusion_int64(const campion::pbqp::capi::Int64Graph* graph, uint64_t seed, campion::diplomat::capi::OptionF64 time_limit, campion::diplomat::capi::OptionU64 node_limit);

    typedef struct campion_pbqp_solve_int64_result {union {campion::pbqp::capi::Int64Result* ok; campion::pbqp::capi::SolveError err;}; bool is_ok;} campion_pbqp_solve_int64_result;
    campion_pbqp_solve_int64_result campion_pbqp_solve_int64(const campion::pbqp::capi::Int64Graph* graph, campion::pbqp::capi::Config config, campion::diplomat::capi::OptionF64 time_limit);

    } // extern "C"
} // namespace capi
} // namespace

namespace campion::pbqp {

inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError> solve_exact(const campion::pbqp::Float64Graph& graph, std::optional<double> time_limit, campion::diplomat::span<const campion::pbqp::Assumption> assumptions, std::optional<campion::diplomat::span<const size_t>> warm_start, std::function<void(double, campion::diplomat::span<const uint64_t>)> on_solution, std::function<void(double)> on_bound) {
    auto result = campion::pbqp::capi::campion_pbqp_solve_exact_float64(graph.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        {reinterpret_cast<const campion::pbqp::capi::Assumption*>(assumptions.data()), assumptions.size()},
        warm_start.has_value() ? (campion::diplomat::capi::OptionUsizeView{ { {warm_start.value().data(), warm_start.value().size()} }, true }) : (campion::diplomat::capi::OptionUsizeView{ {}, false }),
        {new decltype(on_solution)(std::move(on_solution)), campion::diplomat::fn_traits(on_solution).c_run_callback, campion::diplomat::fn_traits(on_solution).c_delete},
        {new decltype(on_bound)(std::move(on_bound)), campion::diplomat::fn_traits(on_bound).c_run_callback, campion::diplomat::fn_traits(on_bound).c_delete});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Float64Result>>(std::unique_ptr<campion::pbqp::Float64Result>(campion::pbqp::Float64Result::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError>(campion::diplomat::Err<campion::pbqp::SolveError>(campion::pbqp::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError> solve_exact(const campion::pbqp::Int64Graph& graph, std::optional<double> time_limit, campion::diplomat::span<const campion::pbqp::Assumption> assumptions, std::optional<campion::diplomat::span<const size_t>> warm_start, std::function<void(int64_t, campion::diplomat::span<const uint64_t>)> on_solution, std::function<void(int64_t)> on_bound) {
    auto result = campion::pbqp::capi::campion_pbqp_solve_exact_int64(graph.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        {reinterpret_cast<const campion::pbqp::capi::Assumption*>(assumptions.data()), assumptions.size()},
        warm_start.has_value() ? (campion::diplomat::capi::OptionUsizeView{ { {warm_start.value().data(), warm_start.value().size()} }, true }) : (campion::diplomat::capi::OptionUsizeView{ {}, false }),
        {new decltype(on_solution)(std::move(on_solution)), campion::diplomat::fn_traits(on_solution).c_run_callback, campion::diplomat::fn_traits(on_solution).c_delete},
        {new decltype(on_bound)(std::move(on_bound)), campion::diplomat::fn_traits(on_bound).c_run_callback, campion::diplomat::fn_traits(on_bound).c_delete});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Int64Result>>(std::unique_ptr<campion::pbqp::Int64Result>(campion::pbqp::Int64Result::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError>(campion::diplomat::Err<campion::pbqp::SolveError>(campion::pbqp::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError> solve_exact(const campion::pbqp::Float64Graph& graph, campion::pbqp::ExactConfig config, const campion::Cancellation& cancellation, std::optional<double> time_limit, campion::diplomat::span<const campion::pbqp::Assumption> assumptions, std::optional<campion::diplomat::span<const size_t>> warm_start, std::function<void(double, campion::diplomat::span<const uint64_t>)> on_solution, std::function<void(double)> on_bound) {
    auto result = campion::pbqp::capi::campion_pbqp_solve_exact_with_cancellation_float64(graph.AsFFI(),
        config.AsFFI(),
        cancellation.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        {reinterpret_cast<const campion::pbqp::capi::Assumption*>(assumptions.data()), assumptions.size()},
        warm_start.has_value() ? (campion::diplomat::capi::OptionUsizeView{ { {warm_start.value().data(), warm_start.value().size()} }, true }) : (campion::diplomat::capi::OptionUsizeView{ {}, false }),
        {new decltype(on_solution)(std::move(on_solution)), campion::diplomat::fn_traits(on_solution).c_run_callback, campion::diplomat::fn_traits(on_solution).c_delete},
        {new decltype(on_bound)(std::move(on_bound)), campion::diplomat::fn_traits(on_bound).c_run_callback, campion::diplomat::fn_traits(on_bound).c_delete});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Float64Result>>(std::unique_ptr<campion::pbqp::Float64Result>(campion::pbqp::Float64Result::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError>(campion::diplomat::Err<campion::pbqp::SolveError>(campion::pbqp::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError> solve_exact(const campion::pbqp::Int64Graph& graph, campion::pbqp::ExactConfig config, const campion::Cancellation& cancellation, std::optional<double> time_limit, campion::diplomat::span<const campion::pbqp::Assumption> assumptions, std::optional<campion::diplomat::span<const size_t>> warm_start, std::function<void(int64_t, campion::diplomat::span<const uint64_t>)> on_solution, std::function<void(int64_t)> on_bound) {
    auto result = campion::pbqp::capi::campion_pbqp_solve_exact_with_cancellation_int64(graph.AsFFI(),
        config.AsFFI(),
        cancellation.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        {reinterpret_cast<const campion::pbqp::capi::Assumption*>(assumptions.data()), assumptions.size()},
        warm_start.has_value() ? (campion::diplomat::capi::OptionUsizeView{ { {warm_start.value().data(), warm_start.value().size()} }, true }) : (campion::diplomat::capi::OptionUsizeView{ {}, false }),
        {new decltype(on_solution)(std::move(on_solution)), campion::diplomat::fn_traits(on_solution).c_run_callback, campion::diplomat::fn_traits(on_solution).c_delete},
        {new decltype(on_bound)(std::move(on_bound)), campion::diplomat::fn_traits(on_bound).c_run_callback, campion::diplomat::fn_traits(on_bound).c_delete});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Int64Result>>(std::unique_ptr<campion::pbqp::Int64Result>(campion::pbqp::Int64Result::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError>(campion::diplomat::Err<campion::pbqp::SolveError>(campion::pbqp::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError> solve_exact(const campion::pbqp::Float64Graph& graph, campion::pbqp::ExactConfig config, std::optional<double> time_limit, campion::diplomat::span<const campion::pbqp::Assumption> assumptions, std::optional<campion::diplomat::span<const size_t>> warm_start, std::function<void(double, campion::diplomat::span<const uint64_t>)> on_solution, std::function<void(double)> on_bound) {
    auto result = campion::pbqp::capi::campion_pbqp_solve_exact_with_config_float64(graph.AsFFI(),
        config.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        {reinterpret_cast<const campion::pbqp::capi::Assumption*>(assumptions.data()), assumptions.size()},
        warm_start.has_value() ? (campion::diplomat::capi::OptionUsizeView{ { {warm_start.value().data(), warm_start.value().size()} }, true }) : (campion::diplomat::capi::OptionUsizeView{ {}, false }),
        {new decltype(on_solution)(std::move(on_solution)), campion::diplomat::fn_traits(on_solution).c_run_callback, campion::diplomat::fn_traits(on_solution).c_delete},
        {new decltype(on_bound)(std::move(on_bound)), campion::diplomat::fn_traits(on_bound).c_run_callback, campion::diplomat::fn_traits(on_bound).c_delete});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Float64Result>>(std::unique_ptr<campion::pbqp::Float64Result>(campion::pbqp::Float64Result::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError>(campion::diplomat::Err<campion::pbqp::SolveError>(campion::pbqp::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError> solve_exact(const campion::pbqp::Int64Graph& graph, campion::pbqp::ExactConfig config, std::optional<double> time_limit, campion::diplomat::span<const campion::pbqp::Assumption> assumptions, std::optional<campion::diplomat::span<const size_t>> warm_start, std::function<void(int64_t, campion::diplomat::span<const uint64_t>)> on_solution, std::function<void(int64_t)> on_bound) {
    auto result = campion::pbqp::capi::campion_pbqp_solve_exact_with_config_int64(graph.AsFFI(),
        config.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        {reinterpret_cast<const campion::pbqp::capi::Assumption*>(assumptions.data()), assumptions.size()},
        warm_start.has_value() ? (campion::diplomat::capi::OptionUsizeView{ { {warm_start.value().data(), warm_start.value().size()} }, true }) : (campion::diplomat::capi::OptionUsizeView{ {}, false }),
        {new decltype(on_solution)(std::move(on_solution)), campion::diplomat::fn_traits(on_solution).c_run_callback, campion::diplomat::fn_traits(on_solution).c_delete},
        {new decltype(on_bound)(std::move(on_bound)), campion::diplomat::fn_traits(on_bound).c_run_callback, campion::diplomat::fn_traits(on_bound).c_delete});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Int64Result>>(std::unique_ptr<campion::pbqp::Int64Result>(campion::pbqp::Int64Result::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError>(campion::diplomat::Err<campion::pbqp::SolveError>(campion::pbqp::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError> solve_exact_with_proof(const campion::pbqp::Float64Graph& graph, campion::pbqp::LocalSearchSeed local_search, std::optional<double> time_limit, campion::diplomat::span<const campion::pbqp::Assumption> assumptions, std::optional<campion::diplomat::span<const size_t>> warm_start, std::string_view opb_path, std::string_view proof_path) {
    auto result = campion::pbqp::capi::campion_pbqp_solve_exact_with_local_search_and_proof_float64(graph.AsFFI(),
        local_search.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        {reinterpret_cast<const campion::pbqp::capi::Assumption*>(assumptions.data()), assumptions.size()},
        warm_start.has_value() ? (campion::diplomat::capi::OptionUsizeView{ { {warm_start.value().data(), warm_start.value().size()} }, true }) : (campion::diplomat::capi::OptionUsizeView{ {}, false }),
        {opb_path.data(), opb_path.size()},
        {proof_path.data(), proof_path.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Float64Result>>(std::unique_ptr<campion::pbqp::Float64Result>(campion::pbqp::Float64Result::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError>(campion::diplomat::Err<campion::pbqp::SolveError>(campion::pbqp::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError> solve_exact_with_proof(const campion::pbqp::Int64Graph& graph, campion::pbqp::LocalSearchSeed local_search, std::optional<double> time_limit, campion::diplomat::span<const campion::pbqp::Assumption> assumptions, std::optional<campion::diplomat::span<const size_t>> warm_start, std::string_view opb_path, std::string_view proof_path) {
    auto result = campion::pbqp::capi::campion_pbqp_solve_exact_with_local_search_and_proof_int64(graph.AsFFI(),
        local_search.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        {reinterpret_cast<const campion::pbqp::capi::Assumption*>(assumptions.data()), assumptions.size()},
        warm_start.has_value() ? (campion::diplomat::capi::OptionUsizeView{ { {warm_start.value().data(), warm_start.value().size()} }, true }) : (campion::diplomat::capi::OptionUsizeView{ {}, false }),
        {opb_path.data(), opb_path.size()},
        {proof_path.data(), proof_path.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Int64Result>>(std::unique_ptr<campion::pbqp::Int64Result>(campion::pbqp::Int64Result::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError>(campion::diplomat::Err<campion::pbqp::SolveError>(campion::pbqp::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError> solve_exact(const campion::pbqp::Float64Graph& graph, campion::pbqp::LocalSearchSeed local_search, std::optional<double> time_limit, campion::diplomat::span<const campion::pbqp::Assumption> assumptions, std::optional<campion::diplomat::span<const size_t>> warm_start, std::function<void(double, campion::diplomat::span<const uint64_t>)> on_solution, std::function<void(double)> on_bound) {
    auto result = campion::pbqp::capi::campion_pbqp_solve_exact_with_local_search_float64(graph.AsFFI(),
        local_search.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        {reinterpret_cast<const campion::pbqp::capi::Assumption*>(assumptions.data()), assumptions.size()},
        warm_start.has_value() ? (campion::diplomat::capi::OptionUsizeView{ { {warm_start.value().data(), warm_start.value().size()} }, true }) : (campion::diplomat::capi::OptionUsizeView{ {}, false }),
        {new decltype(on_solution)(std::move(on_solution)), campion::diplomat::fn_traits(on_solution).c_run_callback, campion::diplomat::fn_traits(on_solution).c_delete},
        {new decltype(on_bound)(std::move(on_bound)), campion::diplomat::fn_traits(on_bound).c_run_callback, campion::diplomat::fn_traits(on_bound).c_delete});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Float64Result>>(std::unique_ptr<campion::pbqp::Float64Result>(campion::pbqp::Float64Result::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError>(campion::diplomat::Err<campion::pbqp::SolveError>(campion::pbqp::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError> solve_exact(const campion::pbqp::Int64Graph& graph, campion::pbqp::LocalSearchSeed local_search, std::optional<double> time_limit, campion::diplomat::span<const campion::pbqp::Assumption> assumptions, std::optional<campion::diplomat::span<const size_t>> warm_start, std::function<void(int64_t, campion::diplomat::span<const uint64_t>)> on_solution, std::function<void(int64_t)> on_bound) {
    auto result = campion::pbqp::capi::campion_pbqp_solve_exact_with_local_search_int64(graph.AsFFI(),
        local_search.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        {reinterpret_cast<const campion::pbqp::capi::Assumption*>(assumptions.data()), assumptions.size()},
        warm_start.has_value() ? (campion::diplomat::capi::OptionUsizeView{ { {warm_start.value().data(), warm_start.value().size()} }, true }) : (campion::diplomat::capi::OptionUsizeView{ {}, false }),
        {new decltype(on_solution)(std::move(on_solution)), campion::diplomat::fn_traits(on_solution).c_run_callback, campion::diplomat::fn_traits(on_solution).c_delete},
        {new decltype(on_bound)(std::move(on_bound)), campion::diplomat::fn_traits(on_bound).c_run_callback, campion::diplomat::fn_traits(on_bound).c_delete});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Int64Result>>(std::unique_ptr<campion::pbqp::Int64Result>(campion::pbqp::Int64Result::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError>(campion::diplomat::Err<campion::pbqp::SolveError>(campion::pbqp::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError> solve_exact(const campion::pbqp::Float64Graph& graph, campion::pbqp::ParallelHbfs parallel_hbfs, std::optional<double> time_limit, campion::diplomat::span<const campion::pbqp::Assumption> assumptions, std::optional<campion::diplomat::span<const size_t>> warm_start, std::function<void(double, campion::diplomat::span<const uint64_t>)> on_solution, std::function<void(double)> on_bound) {
    auto result = campion::pbqp::capi::campion_pbqp_solve_exact_with_parallel_hbfs_float64(graph.AsFFI(),
        parallel_hbfs.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        {reinterpret_cast<const campion::pbqp::capi::Assumption*>(assumptions.data()), assumptions.size()},
        warm_start.has_value() ? (campion::diplomat::capi::OptionUsizeView{ { {warm_start.value().data(), warm_start.value().size()} }, true }) : (campion::diplomat::capi::OptionUsizeView{ {}, false }),
        {new decltype(on_solution)(std::move(on_solution)), campion::diplomat::fn_traits(on_solution).c_run_callback, campion::diplomat::fn_traits(on_solution).c_delete},
        {new decltype(on_bound)(std::move(on_bound)), campion::diplomat::fn_traits(on_bound).c_run_callback, campion::diplomat::fn_traits(on_bound).c_delete});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Float64Result>>(std::unique_ptr<campion::pbqp::Float64Result>(campion::pbqp::Float64Result::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError>(campion::diplomat::Err<campion::pbqp::SolveError>(campion::pbqp::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError> solve_exact(const campion::pbqp::Int64Graph& graph, campion::pbqp::ParallelHbfs parallel_hbfs, std::optional<double> time_limit, campion::diplomat::span<const campion::pbqp::Assumption> assumptions, std::optional<campion::diplomat::span<const size_t>> warm_start, std::function<void(int64_t, campion::diplomat::span<const uint64_t>)> on_solution, std::function<void(int64_t)> on_bound) {
    auto result = campion::pbqp::capi::campion_pbqp_solve_exact_with_parallel_hbfs_int64(graph.AsFFI(),
        parallel_hbfs.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        {reinterpret_cast<const campion::pbqp::capi::Assumption*>(assumptions.data()), assumptions.size()},
        warm_start.has_value() ? (campion::diplomat::capi::OptionUsizeView{ { {warm_start.value().data(), warm_start.value().size()} }, true }) : (campion::diplomat::capi::OptionUsizeView{ {}, false }),
        {new decltype(on_solution)(std::move(on_solution)), campion::diplomat::fn_traits(on_solution).c_run_callback, campion::diplomat::fn_traits(on_solution).c_delete},
        {new decltype(on_bound)(std::move(on_bound)), campion::diplomat::fn_traits(on_bound).c_run_callback, campion::diplomat::fn_traits(on_bound).c_delete});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Int64Result>>(std::unique_ptr<campion::pbqp::Int64Result>(campion::pbqp::Int64Result::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError>(campion::diplomat::Err<campion::pbqp::SolveError>(campion::pbqp::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError> solve_exact_with_proof(const campion::pbqp::Float64Graph& graph, campion::pbqp::ExactConfig config, std::optional<double> time_limit, campion::diplomat::span<const campion::pbqp::Assumption> assumptions, std::optional<campion::diplomat::span<const size_t>> warm_start, std::string_view opb_path, std::string_view proof_path) {
    auto result = campion::pbqp::capi::campion_pbqp_solve_exact_with_proof_float64(graph.AsFFI(),
        config.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        {reinterpret_cast<const campion::pbqp::capi::Assumption*>(assumptions.data()), assumptions.size()},
        warm_start.has_value() ? (campion::diplomat::capi::OptionUsizeView{ { {warm_start.value().data(), warm_start.value().size()} }, true }) : (campion::diplomat::capi::OptionUsizeView{ {}, false }),
        {opb_path.data(), opb_path.size()},
        {proof_path.data(), proof_path.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Float64Result>>(std::unique_ptr<campion::pbqp::Float64Result>(campion::pbqp::Float64Result::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError>(campion::diplomat::Err<campion::pbqp::SolveError>(campion::pbqp::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError> solve_exact_with_proof(const campion::pbqp::Int64Graph& graph, campion::pbqp::ExactConfig config, std::optional<double> time_limit, campion::diplomat::span<const campion::pbqp::Assumption> assumptions, std::optional<campion::diplomat::span<const size_t>> warm_start, std::string_view opb_path, std::string_view proof_path) {
    auto result = campion::pbqp::capi::campion_pbqp_solve_exact_with_proof_int64(graph.AsFFI(),
        config.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        {reinterpret_cast<const campion::pbqp::capi::Assumption*>(assumptions.data()), assumptions.size()},
        warm_start.has_value() ? (campion::diplomat::capi::OptionUsizeView{ { {warm_start.value().data(), warm_start.value().size()} }, true }) : (campion::diplomat::capi::OptionUsizeView{ {}, false }),
        {opb_path.data(), opb_path.size()},
        {proof_path.data(), proof_path.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Int64Result>>(std::unique_ptr<campion::pbqp::Int64Result>(campion::pbqp::Int64Result::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError>(campion::diplomat::Err<campion::pbqp::SolveError>(campion::pbqp::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError> solve(const campion::pbqp::Float64Graph& graph, campion::pbqp::Config config, std::optional<double> time_limit) {
    auto result = campion::pbqp::capi::campion_pbqp_solve_float64(graph.AsFFI(),
        config.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Float64Result>>(std::unique_ptr<campion::pbqp::Float64Result>(campion::pbqp::Float64Result::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError>(campion::diplomat::Err<campion::pbqp::SolveError>(campion::pbqp::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError> solve_fusion(const campion::pbqp::Float64Graph& graph, uint64_t seed, std::optional<double> time_limit, std::optional<uint64_t> node_limit) {
    auto result = campion::pbqp::capi::campion_pbqp_solve_fusion_float64(graph.AsFFI(),
        seed,
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        node_limit.has_value() ? (campion::diplomat::capi::OptionU64{ { node_limit.value() }, true }) : (campion::diplomat::capi::OptionU64{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Float64Result>>(std::unique_ptr<campion::pbqp::Float64Result>(campion::pbqp::Float64Result::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError>(campion::diplomat::Err<campion::pbqp::SolveError>(campion::pbqp::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError> solve_fusion(const campion::pbqp::Int64Graph& graph, uint64_t seed, std::optional<double> time_limit, std::optional<uint64_t> node_limit) {
    auto result = campion::pbqp::capi::campion_pbqp_solve_fusion_int64(graph.AsFFI(),
        seed,
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        node_limit.has_value() ? (campion::diplomat::capi::OptionU64{ { node_limit.value() }, true }) : (campion::diplomat::capi::OptionU64{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Int64Result>>(std::unique_ptr<campion::pbqp::Int64Result>(campion::pbqp::Int64Result::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError>(campion::diplomat::Err<campion::pbqp::SolveError>(campion::pbqp::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError> solve(const campion::pbqp::Int64Graph& graph, campion::pbqp::Config config, std::optional<double> time_limit) {
    auto result = campion::pbqp::capi::campion_pbqp_solve_int64(graph.AsFFI(),
        config.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Int64Result>>(std::unique_ptr<campion::pbqp::Int64Result>(campion::pbqp::Int64Result::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError>(campion::diplomat::Err<campion::pbqp::SolveError>(campion::pbqp::SolveError::FromFFI(result.err)));
}

} // namespace
#endif // CAMPION_pbqp_free_functions_HPP
