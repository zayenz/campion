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
pub mod shop_scheduling;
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
/// ordinary input makes Rust panic through the public API.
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

    /// A handle that stops a running solve from another thread.
    ///
    /// Any thread may call `cancel` while a solve that holds the handle
    /// runs, and the solve then stops as it would at its time limit. A solve
    /// borrows the handle only for its call. Keep the handle alive until
    /// every thread that may call `cancel` is done with it. Once cancelled,
    /// it stays cancelled.
    #[diplomat::opaque]
    pub struct Cancellation(pub(crate) campion_core::Cancellation);

    impl Cancellation {
        /// Returns a handle that nothing has cancelled.
        pub fn create() -> Box<Cancellation> {
            Box::new(Cancellation(campion_core::Cancellation::new()))
        }

        /// Asks every solve that holds this handle to stop.
        pub fn cancel(&self) {
            self.0.cancel();
        }

        /// Returns whether the handle has been cancelled.
        pub fn is_cancelled(&self) -> bool {
            self.0.is_cancelled()
        }
    }
}

// C++ calls `cancel` on one thread while a solve reads the handle on
// another, which Diplomat cannot express, so the handle must be both.
const _: fn() = || {
    fn shared_across_threads<T: Send + Sync>() {}
    shared_across_threads::<ffi::Cancellation>();
};
