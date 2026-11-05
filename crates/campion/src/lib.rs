//! Campion's algorithm families, each behind a default Cargo feature of the same
//! name.

/// Partitioned Boolean Quadratic Programming, from `campion-pbqp`.
///
/// ```
/// use campion::pbqp::Instance;
///
/// let mut builder = Instance::<i64>::builder();
/// builder.add_node(vec![1, 2])?;
/// let instance = builder.build()?;
///
/// assert_eq!(instance.offset(), 0);
/// # Ok::<(), campion::pbqp::BuildError>(())
/// ```
#[cfg(feature = "pbqp")]
pub use campion_pbqp as pbqp;
