//! Logging: `sol_log_data`, `sol_log_compute_units` and the `msg!` macro of each runtime.

/// Logs `data` as one `sol_log_data` entry. Does nothing off chain.
pub fn sol_log_data(data: &[&[u8]]) {
    #[cfg(any(target_os = "solana", target_arch = "bpf"))]
    // SAFETY: `sol_log_data` is a native Solana syscall, and `data` is a valid slice of
    // `(ptr, len)` pairs for the duration of the call.
    unsafe {
        solana_define_syscall::definitions::sol_log_data(
            data.as_ptr() as *const u8,
            data.len() as u64,
        );
    }
    #[cfg(not(any(target_os = "solana", target_arch = "bpf")))]
    let _ = data;
}

/// Logs remaining compute units via `sol_log_compute_units_`.
pub fn sol_log_compute_units() {
    #[cfg(any(target_os = "solana", target_arch = "bpf"))]
    // SAFETY: `sol_log_compute_units_` is a native Solana syscall that takes no arguments.
    unsafe {
        solana_define_syscall::definitions::sol_log_compute_units_();
    }
}

/// `msg!` on the pinocchio runtime: logs a message through `pinocchio_log`'s `Logger`.
/// The buffer is 128 bytes on the stack; use `Logger` directly for longer messages.
#[cfg(feature = "pinocchio")]
#[macro_export]
macro_rules! msg {
    ($msg:expr) => {{
        let mut logger = $crate::pinocchio_log::logger::Logger::<128>::default();
        logger.append($msg);
        logger.log();
    }};
}

/// No-op `msg!` that still type-checks arguments outside `debug-mode`.
#[cfg(all(not(feature = "pinocchio"), not(feature = "debug-mode")))]
#[macro_export]
macro_rules! msg {
    ($msg:expr) => {{
        if false {
            let _: &str = $msg;
        }
    }};
    ($($arg:tt)*) => {{
        if false {
            let _ = $crate::prelude::format!($($arg)*);
        }
    }};
}
