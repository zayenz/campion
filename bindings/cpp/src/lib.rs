//! Diplomat bridge for Campion's C ABI and header-only C++ API.
//!
//! The generated headers live in `bindings/cpp/include`; regenerate them with
//! `just ffi-generate` after changing this bridge.

use std::panic::{AssertUnwindSafe, catch_unwind};

pub mod clique;
pub mod clustering;
pub mod flow;
pub mod graph;
pub mod machine_scheduling;
pub mod network;
pub mod path_search;
pub mod pbqp;
pub mod project_scheduling;
pub mod stable_matching;

/// Runs `operation`, returning the error `panicked` if it panics.
///
/// Diplomat's `extern "C"` functions do not catch panics, so a panic that
/// reached one would abort the C++ program. Every bridge function that runs
/// builder or solver code goes through here.
fn guarded<T, E>(panicked: E, operation: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
    // Builders and graphs hold only owned collections, so an interrupted call
    // leaves them memory safe, and `panicked` tells the caller to discard them.
    catch_unwind(AssertUnwindSafe(|| {
        #[cfg(feature = "panic-injection")]
        panic_injection::panic_if_armed();
        operation()
    }))
    .unwrap_or(Err(panicked))
}

/// Lets the C++ smoke test make the next [`guarded`] call panic, because no
/// Rust panic is reachable through the public API.
#[cfg(feature = "panic-injection")]
mod panic_injection {
    use std::sync::atomic::{AtomicBool, Ordering};

    static ARMED: AtomicBool = AtomicBool::new(false);

    pub(crate) fn panic_if_armed() {
        if ARMED.swap(false, Ordering::Relaxed) {
            panic!("injected panic");
        }
    }

    #[unsafe(no_mangle)]
    extern "C" fn campion_test_panic_on_next_call() {
        ARMED.store(true, Ordering::Relaxed);
    }
}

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
