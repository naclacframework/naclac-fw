#![no_std]

#[cfg(all(feature = "solana", feature = "pinocchio"))]
compile_error!(
    "Naclac Error: the `solana` and `pinocchio` runtimes are mutually exclusive. `pinocchio` is \
     the default; a program that selects `solana` must set `default-features = false` on its \
     `naclac-lang` dependency."
);

pub mod prelude;

#[cfg(not(feature = "pinocchio"))]
pub use naclac_core::naclac_solana_entrypoint;
pub use naclac_core::*;
#[cfg(any(feature = "solana", feature = "pinocchio"))]
pub use naclac_core::{__naclac_panic_handler, __naclac_panic_hook};
pub use naclac_core::{context, cpi, cursor, error, event, system_program, wrappers};

/// Panic hook for `no_std` programs; Solana `token` pulls `std`'s panic handler via SPL.
#[cfg(all(feature = "token", not(feature = "pinocchio")))]
#[doc(hidden)]
#[macro_export]
macro_rules! __naclac_nostd_panic {
    () => {
        $crate::__naclac_panic_hook!();
    };
}

/// `#[panic_handler]` for `no_std` programs without `std` from naclac.
#[cfg(not(all(feature = "token", not(feature = "pinocchio"))))]
#[doc(hidden)]
#[macro_export]
macro_rules! __naclac_nostd_panic {
    () => {
        $crate::__naclac_panic_handler!();
    };
}

#[cfg(all(feature = "token", not(any(feature = "solana", feature = "pinocchio"))))]
compile_error!(
    "Naclac Error: the `token` feature requires `solana` or `pinocchio` to also be enabled."
);

#[cfg(feature = "token")]
pub use naclac_token::{associated_token, constraints as token_constraints, token};

#[cfg(all(
    feature = "metadata",
    not(any(feature = "solana", feature = "pinocchio"))
))]
compile_error!(
    "Naclac Error: the `metadata` feature requires `solana` or `pinocchio` to also be enabled."
);

#[cfg(feature = "metadata")]
pub use naclac_metadata as metadata;

/// Re-exported so generated `idl-build` paths resolve in calling program crates.
#[cfg(feature = "idl-build")]
pub use naclac_idl;
