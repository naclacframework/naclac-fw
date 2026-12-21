//! Solana-target panic support: `custom_panic` when `std` is linked, or
//! `#[panic_handler]` plus `abort` when pure `no_std`. Chosen by `#[program]`.

#[doc(hidden)]
pub use solana_define_syscall::definitions::{
    abort as __abort, sol_log_ as __log, sol_panic_ as __panic,
};

/// `custom_panic` hook for builds linking `std`; skipped under `custom-panic`.
#[doc(hidden)]
#[macro_export]
macro_rules! __naclac_panic_hook {
    () => {
        #[cfg(all(not(feature = "custom-panic"), target_os = "solana"))]
        #[no_mangle]
        fn custom_panic(info: &::core::panic::PanicInfo<'_>) {
            if let Some(message) = info.message().as_str() {
                unsafe { $crate::panic::__log(message.as_ptr(), message.len() as u64) };
            }
            if let Some(location) = info.location() {
                unsafe {
                    $crate::panic::__panic(
                        location.file().as_ptr(),
                        location.file().len() as u64,
                        location.line() as u64,
                        location.column() as u64,
                    )
                }
            }
        }
    };
}

/// `abort` symbol for `static-syscalls` targets; omitted elsewhere to avoid
/// recursing into the loader's syscall resolution.
#[cfg(target_feature = "static-syscalls")]
#[doc(hidden)]
#[macro_export]
macro_rules! __naclac_abort_symbol {
    () => {
        #[no_mangle]
        extern "C" fn abort() -> ! {
            unsafe { $crate::panic::__abort() }
        }
    };
}

#[cfg(not(target_feature = "static-syscalls"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __naclac_abort_symbol {
    () => {};
}

/// `#[panic_handler]` and `abort` for pure `no_std` builds; skipped under `custom-panic`.
#[doc(hidden)]
#[macro_export]
macro_rules! __naclac_panic_handler {
    () => {
        #[cfg(all(not(feature = "custom-panic"), target_os = "solana"))]
        $crate::__naclac_abort_symbol!();

        #[cfg(all(not(feature = "custom-panic"), target_os = "solana"))]
        #[panic_handler]
        fn __naclac_panic(info: &::core::panic::PanicInfo<'_>) -> ! {
            if let Some(message) = info.message().as_str() {
                unsafe { $crate::panic::__log(message.as_ptr(), message.len() as u64) };
            }
            match info.location() {
                Some(location) => unsafe {
                    $crate::panic::__panic(
                        location.file().as_ptr(),
                        location.file().len() as u64,
                        location.line() as u64,
                        location.column() as u64,
                    )
                },
                None => unsafe { $crate::panic::__abort() },
            }
        }
    };
}
