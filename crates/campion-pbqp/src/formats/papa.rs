//! The JSON instances of [pbqp-papa](https://github.com/Maxopoly/pbqp-papa):
//!
//! ```
//! use campion_pbqp::Instance;
//! use campion_pbqp::formats::papa;
//!
//! let file = r#"{
//!   "nodes": [
//!     {"index": 3, "cost": ["0", "∞"]},
//!     {"index": 7, "cost": ["2", "1"]}
//!   ],
//!   "edges": [
//!     {"source": 3, "target": 7, "rows": 2, "columns": 2, "cost": ["0", "5", "1", "∞"]}
//!   ]
//! }"#;
//! let instance: Instance<i64> = papa::read(file.as_bytes())?;
//! assert_eq!(instance.node_count(), 2);
//! assert_eq!(instance.edge_count(), 1);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Every cost is a JSON string, and an edge's matrix is row-major with a row
//! for each option of `source` and a column for each option of `target`. Costs
//! are integers, so an `i64` target keeps them unscaled with zero digits. `"∞"`
//! is infinite, and so is `"INF"`, which pbqp-papa also reads. Node indices need
//! not be dense, so the nodes of the model take the order of the file. The
//! `meta` and `peo` fields say nothing about costs and are ignored.
//!
//! This reader is written by hand with `serde_json`, not with Iris as ADR 0005
//! decides for text formats. Iris reads lines and tokens in a fixed order, so
//! it cannot follow JSON objects, whose keys come in any order and nest, or
//! decode JSON strings. Only a syntax error can name its line. pbqp-papa writes
//! an instance on a single line, so a line number would not help elsewhere.

use serde::Deserialize;

use super::cost::{CostFormat, check_target};
use super::{FileCost, FileNodes, ReadError, ReadErrorKind, whole_file_error};
use crate::{Instance, InstanceBuilder};

const INFINITY_TOKENS: [&str; 2] = ["∞", "INF"];

/// The digits of a file's integer costs, which are never scaled.
const DIGITS: u32 = 0;

#[derive(Deserialize)]
struct File {
    nodes: Vec<FileNode>,
    edges: Vec<FileEdge>,
}

#[derive(Deserialize)]
struct FileNode {
    index: u64,
    cost: Vec<String>,
}

#[derive(Deserialize)]
struct FileEdge {
    source: u64,
    target: u64,
    rows: usize,
    columns: usize,
    cost: Vec<String>,
}

/// Reads an instance.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read<C: FileCost>(input: &[u8]) -> Result<Instance<C>, ReadError> {
    let file: File = serde_json::from_slice(input).map_err(syntax_error)?;
    check_target::<C>(CostFormat::Int)?;
    let mut builder = Instance::builder();
    build(&file, &mut builder).map_err(|kind| ReadError { line: None, kind })?;
    builder.build().map_err(whole_file_error)
}

fn syntax_error(error: serde_json::Error) -> ReadError {
    ReadError {
        line: Some(error.line()),
        kind: ReadErrorKind::Layout {
            message: error.to_string(),
        },
    }
}

fn build<C: FileCost>(file: &File, builder: &mut InstanceBuilder<C>) -> Result<(), ReadErrorKind> {
    let mut nodes = FileNodes::default();
    for node in &file.nodes {
        let id = builder
            .add_node(parse_costs(&node.cost)?)
            .map_err(ReadErrorKind::Build)?;
        nodes.insert(node.index, id)?;
    }
    for edge in &file.edges {
        let source = nodes.get(edge.source)?;
        let target = nodes.get(edge.target)?;
        let matrix = builder
            .add_matrix(edge.rows, edge.columns, parse_costs(&edge.cost)?)
            .map_err(ReadErrorKind::Build)?;
        builder.add_edge(source, target, matrix).map_err(ReadErrorKind::Build)?;
    }
    Ok(())
}

fn parse_costs<C: FileCost>(tokens: &[String]) -> Result<Vec<C>, ReadErrorKind> {
    tokens.iter().map(|token| parse_cost(token)).collect()
}

fn parse_cost<C: FileCost>(token: &str) -> Result<C, ReadErrorKind> {
    if INFINITY_TOKENS.contains(&token) {
        return Ok(C::INFINITY);
    }
    C::parse_finite(token, CostFormat::Int, DIGITS)
}
