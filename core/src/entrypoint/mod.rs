//! The standard solana-runtime entrypoint: the account parser, the default heap allocator and
//! the `naclac_solana_entrypoint!` macro that ties them to a program's `process_instruction`.

mod allocator;
mod deserialize;

pub use {
    allocator::{BumpAllocator, HEAP_LENGTH, HEAP_START_ADDRESS},
    deserialize::{deserialize, Deserialized},
};

pub const SUCCESS: u64 = 0;

/// Defines `entrypoint` wrapping `$process_instruction` with [`deserialize`], returning
/// `InvalidAccountData` on malformed input and forgetting `accounts` because memory is discarded
/// on exit. Installs [`BumpAllocator`] in a [`FailFast`](crate::heap::FailFast) on Solana unless
/// `custom-heap` is enabled.
#[macro_export]
macro_rules! naclac_solana_entrypoint {
    ($process_instruction:ident) => {
        #[no_mangle]
        pub unsafe extern "C" fn entrypoint(input: *mut u8, ix_data: *const u8) -> u64 {
            let Some((program_id, accounts, instruction_data, duplicates)) =
                (unsafe { $crate::entrypoint::deserialize(input, ix_data) })
            else {
                return $crate::prelude::ProgramError::InvalidAccountData.into();
            };
            let result = match $process_instruction(
                program_id,
                &accounts,
                instruction_data,
                duplicates.as_ref(),
            ) {
                Ok(()) => $crate::entrypoint::SUCCESS,
                Err(error) => error.into(),
            };
            ::core::mem::forget(accounts);
            result
        }

        #[cfg(all(not(feature = "custom-heap"), target_os = "solana"))]
        #[global_allocator]
        static __NACLAC_HEAP: $crate::heap::FailFast<$crate::entrypoint::BumpAllocator> =
            $crate::heap::FailFast::new(unsafe {
                $crate::entrypoint::BumpAllocator::with_fixed_address_range(
                    $crate::entrypoint::HEAP_START_ADDRESS as usize,
                    $crate::entrypoint::HEAP_LENGTH,
                )
            });
    };
}
