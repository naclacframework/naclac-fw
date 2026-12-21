//! The macros every program uses: `require!`, `declare_id!`, `address!` and the solana
//! runtime's `solana_declare_id!`.

#[macro_export]
macro_rules! solana_declare_id {
    ($id:expr) => {
        pub const ID: $crate::solana_address::Address = $crate::solana_address::address!($id);
    };
}

/// Concise condition checking that returns a ProgramError.
/// Usage: `require!(condition, MyError::SomeVariant)`
#[macro_export]
macro_rules! require {
    ($cond:expr, $err:expr $(,)?) => {
        if !($cond) {
            return Err(($err).into());
        }
    };
}

/// Declares `pub const ID: Address`, enforcing canonical 32-byte base58 at compile time.
#[macro_export]
macro_rules! declare_id {
    ($id:expr) => {
        #[cfg(feature = "solana")]
        $crate::solana_declare_id!($id);

        #[cfg(not(feature = "solana"))]
        pub const ID: $crate::prelude::Address =
            unsafe { core::mem::transmute($crate::pinocchio::address::address!($id)) };
        #[cfg(not(feature = "solana"))]
        pub fn id() -> $crate::prelude::Address {
            ID
        }

        const _: () = $crate::address_literal::assert_program_address($id);
    };
}

/// Parses a base58 address literal into an `Address` constant.
#[macro_export]
macro_rules! address {
    ($id:expr) => {{
        #[cfg(feature = "solana")]
        {
            $crate::solana_address::address!($id)
        }
        #[cfg(not(feature = "solana"))]
        {
            let __addr: $crate::prelude::Address =
                unsafe { core::mem::transmute($crate::pinocchio::address::address!($id)) };
            __addr
        }
    }};
}
