#ifndef CAMPION_graph_free_functions_HPP
#define CAMPION_graph_free_functions_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "ArborescenceError.hpp"
#include "AssignmentError.hpp"
#include "ChordalOutcome.hpp"
#include "CirculationError.hpp"
#include "CirculationOutcome.hpp"
#include "CliqueError.hpp"
#include "Clustering.hpp"
#include "Colouring.hpp"
#include "ColouringAlgorithm.hpp"
#include "Condensation.hpp"
#include "CoreDecomposition.hpp"
#include "CutError.hpp"
#include "CutTreeError.hpp"
#include "DecompositionAlgorithm.hpp"
#include "Digraph.hpp"
#include "DominatorError.hpp"
#include "DominatorTree.hpp"
#include "EdgeColouring.hpp"
#include "EdgeColouringError.hpp"
#include "EulerError.hpp"
#include "EulerTrail.hpp"
#include "Float64ArborescenceOutcome.hpp"
#include "Float64AssignmentOutcome.hpp"
#include "Float64BottleneckAssignment.hpp"
#include "Float64CutOutcome.hpp"
#include "Float64CutTree.hpp"
#include "Float64Forest.hpp"
#include "Float64KBestAssignments.hpp"
#include "Float64PerfectMatchingOutcome.hpp"
#include "ForestError.hpp"
#include "FormulaError.hpp"
#include "Graph.hpp"
#include "Int64ArborescenceOutcome.hpp"
#include "Int64AssignmentOutcome.hpp"
#include "Int64BottleneckAssignment.hpp"
#include "Int64CutOutcome.hpp"
#include "Int64CutTree.hpp"
#include "Int64Forest.hpp"
#include "Int64KBestAssignments.hpp"
#include "Int64PerfectMatchingOutcome.hpp"
#include "MaximalCliques.hpp"
#include "MeasureError.hpp"
#include "OrderError.hpp"
#include "PlanarityError.hpp"
#include "PlanarityOutcome.hpp"
#include "SccError.hpp"
#include "TreeDecomposition.hpp"
#include "TriangleCounts.hpp"
#include "TrussDecomposition.hpp"
#include "TwoSatFormula.hpp"
#include "TwoSatOutcome.hpp"
#include "WeightError.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    typedef struct campion_graph_bottleneck_assignment_float64_result {union {campion::graph::capi::Float64BottleneckAssignment* ok; campion::graph::capi::AssignmentError err;}; bool is_ok;} campion_graph_bottleneck_assignment_float64_result;
    campion_graph_bottleneck_assignment_float64_result campion_graph_bottleneck_assignment_float64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatBoolView is_right, campion::diplomat::capi::DiplomatF64View costs);

    typedef struct campion_graph_bottleneck_assignment_int64_result {union {campion::graph::capi::Int64BottleneckAssignment* ok; campion::graph::capi::AssignmentError err;}; bool is_ok;} campion_graph_bottleneck_assignment_int64_result;
    campion_graph_bottleneck_assignment_int64_result campion_graph_bottleneck_assignment_int64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatBoolView is_right, campion::diplomat::capi::DiplomatI64View costs);

    typedef struct campion_graph_k_best_assignments_float64_result {union {campion::graph::capi::Float64KBestAssignments* ok; campion::graph::capi::AssignmentError err;}; bool is_ok;} campion_graph_k_best_assignments_float64_result;
    campion_graph_k_best_assignments_float64_result campion_graph_k_best_assignments_float64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatBoolView is_right, campion::diplomat::capi::DiplomatF64View costs, size_t k);

    typedef struct campion_graph_k_best_assignments_int64_result {union {campion::graph::capi::Int64KBestAssignments* ok; campion::graph::capi::AssignmentError err;}; bool is_ok;} campion_graph_k_best_assignments_int64_result;
    campion_graph_k_best_assignments_int64_result campion_graph_k_best_assignments_int64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatBoolView is_right, campion::diplomat::capi::DiplomatI64View costs, size_t k);

    typedef struct campion_graph_feasible_circulation_result {union {campion::graph::capi::CirculationOutcome* ok; campion::graph::capi::CirculationError err;}; bool is_ok;} campion_graph_feasible_circulation_result;
    campion_graph_feasible_circulation_result campion_graph_feasible_circulation(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View supplies, campion::diplomat::capi::DiplomatI64View capacities, campion::diplomat::capi::DiplomatI64View lower_bounds);

    typedef struct campion_graph_dominator_tree_result {union {campion::graph::capi::DominatorTree* ok; campion::graph::capi::DominatorError err;}; bool is_ok;} campion_graph_dominator_tree_result;
    campion_graph_dominator_tree_result campion_graph_dominator_tree(const campion::graph::capi::Digraph* graph, uint32_t root);

    typedef struct campion_graph_euler_trail_directed_result {union {campion::graph::capi::EulerTrail* ok; campion::graph::capi::EulerError err;}; bool is_ok;} campion_graph_euler_trail_directed_result;
    campion_graph_euler_trail_directed_result campion_graph_euler_trail_directed(const campion::graph::capi::Digraph* graph);

    typedef struct campion_graph_euler_trail_undirected_result {union {campion::graph::capi::EulerTrail* ok; campion::graph::capi::EulerError err;}; bool is_ok;} campion_graph_euler_trail_undirected_result;
    campion_graph_euler_trail_undirected_result campion_graph_euler_trail_undirected(const campion::graph::capi::Graph* graph);

    typedef struct campion_graph_two_sat_result {union {campion::graph::capi::TwoSatOutcome* ok; campion::graph::capi::FormulaError err;}; bool is_ok;} campion_graph_two_sat_result;
    campion_graph_two_sat_result campion_graph_two_sat(const campion::graph::capi::TwoSatFormula* formula);

    typedef struct campion_graph_maximal_cliques_result {union {campion::graph::capi::MaximalCliques* ok; campion::graph::capi::CliqueError err;}; bool is_ok;} campion_graph_maximal_cliques_result;
    campion_graph_maximal_cliques_result campion_graph_maximal_cliques(const campion::graph::capi::Graph* graph, campion::diplomat::capi::OptionUsize limit);

    typedef struct campion_graph_colour_edges_result {union {campion::graph::capi::EdgeColouring* ok; campion::graph::capi::EdgeColouringError err;}; bool is_ok;} campion_graph_colour_edges_result;
    campion_graph_colour_edges_result campion_graph_colour_edges(const campion::graph::capi::Graph* graph);

    typedef struct campion_graph_condensation_result {union {campion::graph::capi::Condensation* ok; campion::graph::capi::SccError err;}; bool is_ok;} campion_graph_condensation_result;
    campion_graph_condensation_result campion_graph_condensation(const campion::graph::capi::Digraph* graph);

    typedef struct campion_graph_directed_global_minimum_cut_float64_result {union {campion::graph::capi::Float64CutOutcome* ok; campion::graph::capi::CutError err;}; bool is_ok;} campion_graph_directed_global_minimum_cut_float64_result;
    campion_graph_directed_global_minimum_cut_float64_result campion_graph_directed_global_minimum_cut_float64(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatF64View capacities);

    typedef struct campion_graph_directed_global_minimum_cut_int64_result {union {campion::graph::capi::Int64CutOutcome* ok; campion::graph::capi::CutError err;}; bool is_ok;} campion_graph_directed_global_minimum_cut_int64_result;
    campion_graph_directed_global_minimum_cut_int64_result campion_graph_directed_global_minimum_cut_int64(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View capacities);

    typedef struct campion_graph_global_minimum_cut_float64_result {union {campion::graph::capi::Float64CutOutcome* ok; campion::graph::capi::CutError err;}; bool is_ok;} campion_graph_global_minimum_cut_float64_result;
    campion_graph_global_minimum_cut_float64_result campion_graph_global_minimum_cut_float64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatF64View weights);

    typedef struct campion_graph_global_minimum_cut_int64_result {union {campion::graph::capi::Int64CutOutcome* ok; campion::graph::capi::CutError err;}; bool is_ok;} campion_graph_global_minimum_cut_int64_result;
    campion_graph_global_minimum_cut_int64_result campion_graph_global_minimum_cut_int64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatI64View weights);

    typedef struct campion_graph_minimum_arborescence_float64_result {union {campion::graph::capi::Float64ArborescenceOutcome* ok; campion::graph::capi::ArborescenceError err;}; bool is_ok;} campion_graph_minimum_arborescence_float64_result;
    campion_graph_minimum_arborescence_float64_result campion_graph_minimum_arborescence_float64(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatF64View weights, uint32_t root);

    typedef struct campion_graph_minimum_arborescence_int64_result {union {campion::graph::capi::Int64ArborescenceOutcome* ok; campion::graph::capi::ArborescenceError err;}; bool is_ok;} campion_graph_minimum_arborescence_int64_result;
    campion_graph_minimum_arborescence_int64_result campion_graph_minimum_arborescence_int64(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View weights, uint32_t root);

    typedef struct campion_graph_minimum_assignment_float64_result {union {campion::graph::capi::Float64AssignmentOutcome* ok; campion::graph::capi::AssignmentError err;}; bool is_ok;} campion_graph_minimum_assignment_float64_result;
    campion_graph_minimum_assignment_float64_result campion_graph_minimum_assignment_float64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatBoolView is_right, campion::diplomat::capi::DiplomatF64View costs);

    typedef struct campion_graph_minimum_assignment_int64_result {union {campion::graph::capi::Int64AssignmentOutcome* ok; campion::graph::capi::AssignmentError err;}; bool is_ok;} campion_graph_minimum_assignment_int64_result;
    campion_graph_minimum_assignment_int64_result campion_graph_minimum_assignment_int64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatBoolView is_right, campion::diplomat::capi::DiplomatI64View costs);

    typedef struct campion_graph_minimum_cut_tree_float64_result {union {campion::graph::capi::Float64CutTree* ok; campion::graph::capi::CutTreeError err;}; bool is_ok;} campion_graph_minimum_cut_tree_float64_result;
    campion_graph_minimum_cut_tree_float64_result campion_graph_minimum_cut_tree_float64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatF64View weights);

    typedef struct campion_graph_minimum_cut_tree_int64_result {union {campion::graph::capi::Int64CutTree* ok; campion::graph::capi::CutTreeError err;}; bool is_ok;} campion_graph_minimum_cut_tree_int64_result;
    campion_graph_minimum_cut_tree_int64_result campion_graph_minimum_cut_tree_int64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatI64View weights);

    typedef struct campion_graph_minimum_spanning_forest_float64_result {union {campion::graph::capi::Float64Forest* ok; campion::graph::capi::ForestError err;}; bool is_ok;} campion_graph_minimum_spanning_forest_float64_result;
    campion_graph_minimum_spanning_forest_float64_result campion_graph_minimum_spanning_forest_float64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatF64View weights);

    typedef struct campion_graph_minimum_spanning_forest_int64_result {union {campion::graph::capi::Int64Forest* ok; campion::graph::capi::ForestError err;}; bool is_ok;} campion_graph_minimum_spanning_forest_int64_result;
    campion_graph_minimum_spanning_forest_int64_result campion_graph_minimum_spanning_forest_int64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatI64View weights);

    typedef struct campion_graph_minimum_weight_perfect_matching_float64_result {union {campion::graph::capi::Float64PerfectMatchingOutcome* ok; campion::graph::capi::WeightError err;}; bool is_ok;} campion_graph_minimum_weight_perfect_matching_float64_result;
    campion_graph_minimum_weight_perfect_matching_float64_result campion_graph_minimum_weight_perfect_matching_float64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatF64View weights);

    typedef struct campion_graph_minimum_weight_perfect_matching_int64_result {union {campion::graph::capi::Int64PerfectMatchingOutcome* ok; campion::graph::capi::WeightError err;}; bool is_ok;} campion_graph_minimum_weight_perfect_matching_int64_result;
    campion_graph_minimum_weight_perfect_matching_int64_result campion_graph_minimum_weight_perfect_matching_int64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatI64View weights);

    typedef struct campion_graph_clustering_directed_result {union {campion::graph::capi::Clustering* ok; campion::graph::capi::MeasureError err;}; bool is_ok;} campion_graph_clustering_directed_result;
    campion_graph_clustering_directed_result campion_graph_clustering_directed(const campion::graph::capi::Digraph* graph);

    typedef struct campion_graph_clustering_undirected_result {union {campion::graph::capi::Clustering* ok; campion::graph::capi::MeasureError err;}; bool is_ok;} campion_graph_clustering_undirected_result;
    campion_graph_clustering_undirected_result campion_graph_clustering_undirected(const campion::graph::capi::Graph* graph);

    typedef struct campion_graph_triangle_counts_directed_result {union {campion::graph::capi::TriangleCounts* ok; campion::graph::capi::MeasureError err;}; bool is_ok;} campion_graph_triangle_counts_directed_result;
    campion_graph_triangle_counts_directed_result campion_graph_triangle_counts_directed(const campion::graph::capi::Digraph* graph);

    typedef struct campion_graph_triangle_counts_undirected_result {union {campion::graph::capi::TriangleCounts* ok; campion::graph::capi::MeasureError err;}; bool is_ok;} campion_graph_triangle_counts_undirected_result;
    campion_graph_triangle_counts_undirected_result campion_graph_triangle_counts_undirected(const campion::graph::capi::Graph* graph);

    typedef struct campion_graph_truss_decomposition_directed_result {union {campion::graph::capi::TrussDecomposition* ok; campion::graph::capi::MeasureError err;}; bool is_ok;} campion_graph_truss_decomposition_directed_result;
    campion_graph_truss_decomposition_directed_result campion_graph_truss_decomposition_directed(const campion::graph::capi::Digraph* graph);

    typedef struct campion_graph_truss_decomposition_undirected_result {union {campion::graph::capi::TrussDecomposition* ok; campion::graph::capi::MeasureError err;}; bool is_ok;} campion_graph_truss_decomposition_undirected_result;
    campion_graph_truss_decomposition_undirected_result campion_graph_truss_decomposition_undirected(const campion::graph::capi::Graph* graph);

    typedef struct campion_graph_core_decomposition_result {union {campion::graph::capi::CoreDecomposition* ok; campion::graph::capi::OrderError err;}; bool is_ok;} campion_graph_core_decomposition_result;
    campion_graph_core_decomposition_result campion_graph_core_decomposition(const campion::graph::capi::Graph* graph);

    typedef struct campion_graph_greedy_colouring_result {union {campion::graph::capi::Colouring* ok; campion::graph::capi::OrderError err;}; bool is_ok;} campion_graph_greedy_colouring_result;
    campion_graph_greedy_colouring_result campion_graph_greedy_colouring(const campion::graph::capi::Graph* graph, campion::graph::capi::ColouringAlgorithm algorithm);

    typedef struct campion_graph_recognise_chordal_result {union {campion::graph::capi::ChordalOutcome* ok; campion::graph::capi::OrderError err;}; bool is_ok;} campion_graph_recognise_chordal_result;
    campion_graph_recognise_chordal_result campion_graph_recognise_chordal(const campion::graph::capi::Graph* graph);

    typedef struct campion_graph_tree_decomposition_result {union {campion::graph::capi::TreeDecomposition* ok; campion::graph::capi::OrderError err;}; bool is_ok;} campion_graph_tree_decomposition_result;
    campion_graph_tree_decomposition_result campion_graph_tree_decomposition(const campion::graph::capi::Graph* graph, campion::graph::capi::DecompositionAlgorithm algorithm);

    typedef struct campion_graph_is_planar_result {union {bool ok; campion::graph::capi::PlanarityError err;}; bool is_ok;} campion_graph_is_planar_result;
    campion_graph_is_planar_result campion_graph_is_planar(const campion::graph::capi::Graph* graph);

    typedef struct campion_graph_planarity_result {union {campion::graph::capi::PlanarityOutcome* ok; campion::graph::capi::PlanarityError err;}; bool is_ok;} campion_graph_planarity_result;
    campion_graph_planarity_result campion_graph_planarity(const campion::graph::capi::Graph* graph);

    } // extern "C"
} // namespace capi
} // namespace

namespace campion::graph {

inline campion::diplomat::result<std::unique_ptr<campion::graph::Float64BottleneckAssignment>, campion::graph::AssignmentError> bottleneck_assignment(const campion::graph::Graph& graph, campion::diplomat::span<const bool> is_right, campion::diplomat::span<const double> costs) {
    auto result = campion::graph::capi::campion_graph_bottleneck_assignment_float64(graph.AsFFI(),
        {is_right.data(), is_right.size()},
        {costs.data(), costs.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Float64BottleneckAssignment>, campion::graph::AssignmentError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Float64BottleneckAssignment>>(std::unique_ptr<campion::graph::Float64BottleneckAssignment>(campion::graph::Float64BottleneckAssignment::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Float64BottleneckAssignment>, campion::graph::AssignmentError>(campion::diplomat::Err<campion::graph::AssignmentError>(campion::graph::AssignmentError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Int64BottleneckAssignment>, campion::graph::AssignmentError> bottleneck_assignment(const campion::graph::Graph& graph, campion::diplomat::span<const bool> is_right, campion::diplomat::span<const int64_t> costs) {
    auto result = campion::graph::capi::campion_graph_bottleneck_assignment_int64(graph.AsFFI(),
        {is_right.data(), is_right.size()},
        {costs.data(), costs.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Int64BottleneckAssignment>, campion::graph::AssignmentError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Int64BottleneckAssignment>>(std::unique_ptr<campion::graph::Int64BottleneckAssignment>(campion::graph::Int64BottleneckAssignment::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Int64BottleneckAssignment>, campion::graph::AssignmentError>(campion::diplomat::Err<campion::graph::AssignmentError>(campion::graph::AssignmentError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Float64KBestAssignments>, campion::graph::AssignmentError> k_best_assignments(const campion::graph::Graph& graph, campion::diplomat::span<const bool> is_right, campion::diplomat::span<const double> costs, size_t k) {
    auto result = campion::graph::capi::campion_graph_k_best_assignments_float64(graph.AsFFI(),
        {is_right.data(), is_right.size()},
        {costs.data(), costs.size()},
        k);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Float64KBestAssignments>, campion::graph::AssignmentError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Float64KBestAssignments>>(std::unique_ptr<campion::graph::Float64KBestAssignments>(campion::graph::Float64KBestAssignments::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Float64KBestAssignments>, campion::graph::AssignmentError>(campion::diplomat::Err<campion::graph::AssignmentError>(campion::graph::AssignmentError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Int64KBestAssignments>, campion::graph::AssignmentError> k_best_assignments(const campion::graph::Graph& graph, campion::diplomat::span<const bool> is_right, campion::diplomat::span<const int64_t> costs, size_t k) {
    auto result = campion::graph::capi::campion_graph_k_best_assignments_int64(graph.AsFFI(),
        {is_right.data(), is_right.size()},
        {costs.data(), costs.size()},
        k);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Int64KBestAssignments>, campion::graph::AssignmentError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Int64KBestAssignments>>(std::unique_ptr<campion::graph::Int64KBestAssignments>(campion::graph::Int64KBestAssignments::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Int64KBestAssignments>, campion::graph::AssignmentError>(campion::diplomat::Err<campion::graph::AssignmentError>(campion::graph::AssignmentError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::CirculationOutcome>, campion::graph::CirculationError> feasible_circulation(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> supplies, campion::diplomat::span<const int64_t> capacities, campion::diplomat::span<const int64_t> lower_bounds) {
    auto result = campion::graph::capi::campion_graph_feasible_circulation(graph.AsFFI(),
        {supplies.data(), supplies.size()},
        {capacities.data(), capacities.size()},
        {lower_bounds.data(), lower_bounds.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::CirculationOutcome>, campion::graph::CirculationError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::CirculationOutcome>>(std::unique_ptr<campion::graph::CirculationOutcome>(campion::graph::CirculationOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::CirculationOutcome>, campion::graph::CirculationError>(campion::diplomat::Err<campion::graph::CirculationError>(campion::graph::CirculationError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::DominatorTree>, campion::graph::DominatorError> dominator_tree(const campion::graph::Digraph& graph, uint32_t root) {
    auto result = campion::graph::capi::campion_graph_dominator_tree(graph.AsFFI(),
        root);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::DominatorTree>, campion::graph::DominatorError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::DominatorTree>>(std::unique_ptr<campion::graph::DominatorTree>(campion::graph::DominatorTree::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::DominatorTree>, campion::graph::DominatorError>(campion::diplomat::Err<campion::graph::DominatorError>(campion::graph::DominatorError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::EulerTrail>, campion::graph::EulerError> euler_trail(const campion::graph::Digraph& graph) {
    auto result = campion::graph::capi::campion_graph_euler_trail_directed(graph.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::EulerTrail>, campion::graph::EulerError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::EulerTrail>>(std::unique_ptr<campion::graph::EulerTrail>(campion::graph::EulerTrail::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::EulerTrail>, campion::graph::EulerError>(campion::diplomat::Err<campion::graph::EulerError>(campion::graph::EulerError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::EulerTrail>, campion::graph::EulerError> euler_trail(const campion::graph::Graph& graph) {
    auto result = campion::graph::capi::campion_graph_euler_trail_undirected(graph.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::EulerTrail>, campion::graph::EulerError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::EulerTrail>>(std::unique_ptr<campion::graph::EulerTrail>(campion::graph::EulerTrail::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::EulerTrail>, campion::graph::EulerError>(campion::diplomat::Err<campion::graph::EulerError>(campion::graph::EulerError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::TwoSatOutcome>, campion::graph::FormulaError> two_sat(const campion::graph::TwoSatFormula& formula) {
    auto result = campion::graph::capi::campion_graph_two_sat(formula.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::TwoSatOutcome>, campion::graph::FormulaError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::TwoSatOutcome>>(std::unique_ptr<campion::graph::TwoSatOutcome>(campion::graph::TwoSatOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::TwoSatOutcome>, campion::graph::FormulaError>(campion::diplomat::Err<campion::graph::FormulaError>(campion::graph::FormulaError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::MaximalCliques>, campion::graph::CliqueError> maximal_cliques(const campion::graph::Graph& graph, std::optional<size_t> limit) {
    auto result = campion::graph::capi::campion_graph_maximal_cliques(graph.AsFFI(),
        limit.has_value() ? (campion::diplomat::capi::OptionUsize{ { limit.value() }, true }) : (campion::diplomat::capi::OptionUsize{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::MaximalCliques>, campion::graph::CliqueError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::MaximalCliques>>(std::unique_ptr<campion::graph::MaximalCliques>(campion::graph::MaximalCliques::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::MaximalCliques>, campion::graph::CliqueError>(campion::diplomat::Err<campion::graph::CliqueError>(campion::graph::CliqueError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::EdgeColouring>, campion::graph::EdgeColouringError> colour_edges(const campion::graph::Graph& graph) {
    auto result = campion::graph::capi::campion_graph_colour_edges(graph.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::EdgeColouring>, campion::graph::EdgeColouringError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::EdgeColouring>>(std::unique_ptr<campion::graph::EdgeColouring>(campion::graph::EdgeColouring::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::EdgeColouring>, campion::graph::EdgeColouringError>(campion::diplomat::Err<campion::graph::EdgeColouringError>(campion::graph::EdgeColouringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Condensation>, campion::graph::SccError> condensation(const campion::graph::Digraph& graph) {
    auto result = campion::graph::capi::campion_graph_condensation(graph.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Condensation>, campion::graph::SccError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Condensation>>(std::unique_ptr<campion::graph::Condensation>(campion::graph::Condensation::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Condensation>, campion::graph::SccError>(campion::diplomat::Err<campion::graph::SccError>(campion::graph::SccError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Float64CutOutcome>, campion::graph::CutError> global_minimum_cut(const campion::graph::Digraph& graph, campion::diplomat::span<const double> capacities) {
    auto result = campion::graph::capi::campion_graph_directed_global_minimum_cut_float64(graph.AsFFI(),
        {capacities.data(), capacities.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Float64CutOutcome>, campion::graph::CutError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Float64CutOutcome>>(std::unique_ptr<campion::graph::Float64CutOutcome>(campion::graph::Float64CutOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Float64CutOutcome>, campion::graph::CutError>(campion::diplomat::Err<campion::graph::CutError>(campion::graph::CutError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Int64CutOutcome>, campion::graph::CutError> global_minimum_cut(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> capacities) {
    auto result = campion::graph::capi::campion_graph_directed_global_minimum_cut_int64(graph.AsFFI(),
        {capacities.data(), capacities.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Int64CutOutcome>, campion::graph::CutError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Int64CutOutcome>>(std::unique_ptr<campion::graph::Int64CutOutcome>(campion::graph::Int64CutOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Int64CutOutcome>, campion::graph::CutError>(campion::diplomat::Err<campion::graph::CutError>(campion::graph::CutError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Float64CutOutcome>, campion::graph::CutError> global_minimum_cut(const campion::graph::Graph& graph, campion::diplomat::span<const double> weights) {
    auto result = campion::graph::capi::campion_graph_global_minimum_cut_float64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Float64CutOutcome>, campion::graph::CutError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Float64CutOutcome>>(std::unique_ptr<campion::graph::Float64CutOutcome>(campion::graph::Float64CutOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Float64CutOutcome>, campion::graph::CutError>(campion::diplomat::Err<campion::graph::CutError>(campion::graph::CutError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Int64CutOutcome>, campion::graph::CutError> global_minimum_cut(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> weights) {
    auto result = campion::graph::capi::campion_graph_global_minimum_cut_int64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Int64CutOutcome>, campion::graph::CutError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Int64CutOutcome>>(std::unique_ptr<campion::graph::Int64CutOutcome>(campion::graph::Int64CutOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Int64CutOutcome>, campion::graph::CutError>(campion::diplomat::Err<campion::graph::CutError>(campion::graph::CutError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Float64ArborescenceOutcome>, campion::graph::ArborescenceError> minimum_arborescence(const campion::graph::Digraph& graph, campion::diplomat::span<const double> weights, uint32_t root) {
    auto result = campion::graph::capi::campion_graph_minimum_arborescence_float64(graph.AsFFI(),
        {weights.data(), weights.size()},
        root);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Float64ArborescenceOutcome>, campion::graph::ArborescenceError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Float64ArborescenceOutcome>>(std::unique_ptr<campion::graph::Float64ArborescenceOutcome>(campion::graph::Float64ArborescenceOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Float64ArborescenceOutcome>, campion::graph::ArborescenceError>(campion::diplomat::Err<campion::graph::ArborescenceError>(campion::graph::ArborescenceError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Int64ArborescenceOutcome>, campion::graph::ArborescenceError> minimum_arborescence(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> weights, uint32_t root) {
    auto result = campion::graph::capi::campion_graph_minimum_arborescence_int64(graph.AsFFI(),
        {weights.data(), weights.size()},
        root);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Int64ArborescenceOutcome>, campion::graph::ArborescenceError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Int64ArborescenceOutcome>>(std::unique_ptr<campion::graph::Int64ArborescenceOutcome>(campion::graph::Int64ArborescenceOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Int64ArborescenceOutcome>, campion::graph::ArborescenceError>(campion::diplomat::Err<campion::graph::ArborescenceError>(campion::graph::ArborescenceError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Float64AssignmentOutcome>, campion::graph::AssignmentError> minimum_assignment(const campion::graph::Graph& graph, campion::diplomat::span<const bool> is_right, campion::diplomat::span<const double> costs) {
    auto result = campion::graph::capi::campion_graph_minimum_assignment_float64(graph.AsFFI(),
        {is_right.data(), is_right.size()},
        {costs.data(), costs.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Float64AssignmentOutcome>, campion::graph::AssignmentError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Float64AssignmentOutcome>>(std::unique_ptr<campion::graph::Float64AssignmentOutcome>(campion::graph::Float64AssignmentOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Float64AssignmentOutcome>, campion::graph::AssignmentError>(campion::diplomat::Err<campion::graph::AssignmentError>(campion::graph::AssignmentError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Int64AssignmentOutcome>, campion::graph::AssignmentError> minimum_assignment(const campion::graph::Graph& graph, campion::diplomat::span<const bool> is_right, campion::diplomat::span<const int64_t> costs) {
    auto result = campion::graph::capi::campion_graph_minimum_assignment_int64(graph.AsFFI(),
        {is_right.data(), is_right.size()},
        {costs.data(), costs.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Int64AssignmentOutcome>, campion::graph::AssignmentError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Int64AssignmentOutcome>>(std::unique_ptr<campion::graph::Int64AssignmentOutcome>(campion::graph::Int64AssignmentOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Int64AssignmentOutcome>, campion::graph::AssignmentError>(campion::diplomat::Err<campion::graph::AssignmentError>(campion::graph::AssignmentError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Float64CutTree>, campion::graph::CutTreeError> minimum_cut_tree(const campion::graph::Graph& graph, campion::diplomat::span<const double> weights) {
    auto result = campion::graph::capi::campion_graph_minimum_cut_tree_float64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Float64CutTree>, campion::graph::CutTreeError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Float64CutTree>>(std::unique_ptr<campion::graph::Float64CutTree>(campion::graph::Float64CutTree::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Float64CutTree>, campion::graph::CutTreeError>(campion::diplomat::Err<campion::graph::CutTreeError>(campion::graph::CutTreeError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Int64CutTree>, campion::graph::CutTreeError> minimum_cut_tree(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> weights) {
    auto result = campion::graph::capi::campion_graph_minimum_cut_tree_int64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Int64CutTree>, campion::graph::CutTreeError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Int64CutTree>>(std::unique_ptr<campion::graph::Int64CutTree>(campion::graph::Int64CutTree::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Int64CutTree>, campion::graph::CutTreeError>(campion::diplomat::Err<campion::graph::CutTreeError>(campion::graph::CutTreeError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Float64Forest>, campion::graph::ForestError> minimum_spanning_forest(const campion::graph::Graph& graph, campion::diplomat::span<const double> weights) {
    auto result = campion::graph::capi::campion_graph_minimum_spanning_forest_float64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Float64Forest>, campion::graph::ForestError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Float64Forest>>(std::unique_ptr<campion::graph::Float64Forest>(campion::graph::Float64Forest::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Float64Forest>, campion::graph::ForestError>(campion::diplomat::Err<campion::graph::ForestError>(campion::graph::ForestError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Int64Forest>, campion::graph::ForestError> minimum_spanning_forest(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> weights) {
    auto result = campion::graph::capi::campion_graph_minimum_spanning_forest_int64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Int64Forest>, campion::graph::ForestError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Int64Forest>>(std::unique_ptr<campion::graph::Int64Forest>(campion::graph::Int64Forest::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Int64Forest>, campion::graph::ForestError>(campion::diplomat::Err<campion::graph::ForestError>(campion::graph::ForestError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Float64PerfectMatchingOutcome>, campion::graph::WeightError> minimum_weight_perfect_matching(const campion::graph::Graph& graph, campion::diplomat::span<const double> weights) {
    auto result = campion::graph::capi::campion_graph_minimum_weight_perfect_matching_float64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Float64PerfectMatchingOutcome>, campion::graph::WeightError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Float64PerfectMatchingOutcome>>(std::unique_ptr<campion::graph::Float64PerfectMatchingOutcome>(campion::graph::Float64PerfectMatchingOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Float64PerfectMatchingOutcome>, campion::graph::WeightError>(campion::diplomat::Err<campion::graph::WeightError>(campion::graph::WeightError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Int64PerfectMatchingOutcome>, campion::graph::WeightError> minimum_weight_perfect_matching(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> weights) {
    auto result = campion::graph::capi::campion_graph_minimum_weight_perfect_matching_int64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Int64PerfectMatchingOutcome>, campion::graph::WeightError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Int64PerfectMatchingOutcome>>(std::unique_ptr<campion::graph::Int64PerfectMatchingOutcome>(campion::graph::Int64PerfectMatchingOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Int64PerfectMatchingOutcome>, campion::graph::WeightError>(campion::diplomat::Err<campion::graph::WeightError>(campion::graph::WeightError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Clustering>, campion::graph::MeasureError> clustering(const campion::graph::Digraph& graph) {
    auto result = campion::graph::capi::campion_graph_clustering_directed(graph.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Clustering>, campion::graph::MeasureError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Clustering>>(std::unique_ptr<campion::graph::Clustering>(campion::graph::Clustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Clustering>, campion::graph::MeasureError>(campion::diplomat::Err<campion::graph::MeasureError>(campion::graph::MeasureError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Clustering>, campion::graph::MeasureError> clustering(const campion::graph::Graph& graph) {
    auto result = campion::graph::capi::campion_graph_clustering_undirected(graph.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Clustering>, campion::graph::MeasureError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Clustering>>(std::unique_ptr<campion::graph::Clustering>(campion::graph::Clustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Clustering>, campion::graph::MeasureError>(campion::diplomat::Err<campion::graph::MeasureError>(campion::graph::MeasureError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::TriangleCounts>, campion::graph::MeasureError> triangle_counts(const campion::graph::Digraph& graph) {
    auto result = campion::graph::capi::campion_graph_triangle_counts_directed(graph.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::TriangleCounts>, campion::graph::MeasureError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::TriangleCounts>>(std::unique_ptr<campion::graph::TriangleCounts>(campion::graph::TriangleCounts::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::TriangleCounts>, campion::graph::MeasureError>(campion::diplomat::Err<campion::graph::MeasureError>(campion::graph::MeasureError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::TriangleCounts>, campion::graph::MeasureError> triangle_counts(const campion::graph::Graph& graph) {
    auto result = campion::graph::capi::campion_graph_triangle_counts_undirected(graph.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::TriangleCounts>, campion::graph::MeasureError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::TriangleCounts>>(std::unique_ptr<campion::graph::TriangleCounts>(campion::graph::TriangleCounts::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::TriangleCounts>, campion::graph::MeasureError>(campion::diplomat::Err<campion::graph::MeasureError>(campion::graph::MeasureError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::TrussDecomposition>, campion::graph::MeasureError> truss_decomposition(const campion::graph::Digraph& graph) {
    auto result = campion::graph::capi::campion_graph_truss_decomposition_directed(graph.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::TrussDecomposition>, campion::graph::MeasureError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::TrussDecomposition>>(std::unique_ptr<campion::graph::TrussDecomposition>(campion::graph::TrussDecomposition::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::TrussDecomposition>, campion::graph::MeasureError>(campion::diplomat::Err<campion::graph::MeasureError>(campion::graph::MeasureError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::TrussDecomposition>, campion::graph::MeasureError> truss_decomposition(const campion::graph::Graph& graph) {
    auto result = campion::graph::capi::campion_graph_truss_decomposition_undirected(graph.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::TrussDecomposition>, campion::graph::MeasureError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::TrussDecomposition>>(std::unique_ptr<campion::graph::TrussDecomposition>(campion::graph::TrussDecomposition::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::TrussDecomposition>, campion::graph::MeasureError>(campion::diplomat::Err<campion::graph::MeasureError>(campion::graph::MeasureError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::CoreDecomposition>, campion::graph::OrderError> core_decomposition(const campion::graph::Graph& graph) {
    auto result = campion::graph::capi::campion_graph_core_decomposition(graph.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::CoreDecomposition>, campion::graph::OrderError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::CoreDecomposition>>(std::unique_ptr<campion::graph::CoreDecomposition>(campion::graph::CoreDecomposition::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::CoreDecomposition>, campion::graph::OrderError>(campion::diplomat::Err<campion::graph::OrderError>(campion::graph::OrderError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Colouring>, campion::graph::OrderError> greedy_colouring(const campion::graph::Graph& graph, campion::graph::ColouringAlgorithm algorithm) {
    auto result = campion::graph::capi::campion_graph_greedy_colouring(graph.AsFFI(),
        algorithm.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Colouring>, campion::graph::OrderError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Colouring>>(std::unique_ptr<campion::graph::Colouring>(campion::graph::Colouring::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Colouring>, campion::graph::OrderError>(campion::diplomat::Err<campion::graph::OrderError>(campion::graph::OrderError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::ChordalOutcome>, campion::graph::OrderError> recognise_chordal(const campion::graph::Graph& graph) {
    auto result = campion::graph::capi::campion_graph_recognise_chordal(graph.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::ChordalOutcome>, campion::graph::OrderError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::ChordalOutcome>>(std::unique_ptr<campion::graph::ChordalOutcome>(campion::graph::ChordalOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::ChordalOutcome>, campion::graph::OrderError>(campion::diplomat::Err<campion::graph::OrderError>(campion::graph::OrderError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::TreeDecomposition>, campion::graph::OrderError> tree_decomposition(const campion::graph::Graph& graph, campion::graph::DecompositionAlgorithm algorithm) {
    auto result = campion::graph::capi::campion_graph_tree_decomposition(graph.AsFFI(),
        algorithm.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::TreeDecomposition>, campion::graph::OrderError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::TreeDecomposition>>(std::unique_ptr<campion::graph::TreeDecomposition>(campion::graph::TreeDecomposition::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::TreeDecomposition>, campion::graph::OrderError>(campion::diplomat::Err<campion::graph::OrderError>(campion::graph::OrderError::FromFFI(result.err)));
}
inline campion::diplomat::result<bool, campion::graph::PlanarityError> is_planar(const campion::graph::Graph& graph) {
    auto result = campion::graph::capi::campion_graph_is_planar(graph.AsFFI());
    return result.is_ok ? campion::diplomat::result<bool, campion::graph::PlanarityError>(campion::diplomat::Ok<bool>(result.ok)) : campion::diplomat::result<bool, campion::graph::PlanarityError>(campion::diplomat::Err<campion::graph::PlanarityError>(campion::graph::PlanarityError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::PlanarityOutcome>, campion::graph::PlanarityError> planarity(const campion::graph::Graph& graph) {
    auto result = campion::graph::capi::campion_graph_planarity(graph.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::PlanarityOutcome>, campion::graph::PlanarityError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::PlanarityOutcome>>(std::unique_ptr<campion::graph::PlanarityOutcome>(campion::graph::PlanarityOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::PlanarityOutcome>, campion::graph::PlanarityError>(campion::diplomat::Err<campion::graph::PlanarityError>(campion::graph::PlanarityError::FromFFI(result.err)));
}

} // namespace
#endif // CAMPION_graph_free_functions_HPP
