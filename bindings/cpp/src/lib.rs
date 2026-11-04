//! Diplomat bridge for Campion's C ABI and header-only C++ API.
//!
//! The generated headers live in `bindings/cpp/include`; regenerate them with
//! `just ffi-generate` after changing this bridge.

#[diplomat::bridge]
#[diplomat::abi_rename = "campion_{0}"]
pub mod ffi {
    use diplomat_runtime::DiplomatWrite;
    use std::fmt::Write;

    /// Writes the Campion version.
    pub fn version(out: &mut DiplomatWrite) {
        let _ = out.write_str(campion_core::version());
    }
}
