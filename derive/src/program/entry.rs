//! Output assembly for `#[program]`: layout/runtime guards, entrypoints,
//! discriminator dispatch, event-CPI receivers, and the rewritten module.

use {
    super::{
        discriminators::disc_read_tokens,
        idl_build::{build_idl_assembler, IdlBuildIx},
        runtime_support::panic_support_tokens,
    },
    proc_macro2::TokenStream,
    quote::quote,
    syn::{Item, Visibility},
};

pub(super) struct ProgramParts<'a> {
    pub(super) mod_vis: &'a Visibility,
    pub(super) mod_name: &'a syn::Ident,
    pub(super) processed_content_items: &'a [Item],
    pub(super) ix_disc_len: usize,
    pub(super) dispatch_arms: &'a [(TokenStream, TokenStream)],
    pub(super) idl_build_ixs: &'a [IdlBuildIx],
    pub(super) event_tag_bytes: &'a [u8],
    pub(super) event_cpi_receive_fns: &'a TokenStream,
}

pub(super) fn program_tokens(parts: ProgramParts) -> TokenStream {
    let ProgramParts {
        mod_vis,
        mod_name,
        processed_content_items,
        ix_disc_len,
        dispatch_arms,
        idl_build_ixs,
        event_tag_bytes,
        event_cpi_receive_fns,
    } = parts;

    let match_arms: Vec<proc_macro2::TokenStream> = dispatch_arms
        .iter()
        .map(|(pattern, body)| quote! { #pattern => { #body } })
        .collect();
    let direct_return_arms: Vec<proc_macro2::TokenStream> = dispatch_arms
        .iter()
        .map(|(pattern, body)| {
            quote! {
                #pattern => naclac_lang::prelude::program_result_to_u64({ #body })
            }
        })
        .collect();

    let idl_assembler_tokens = build_idl_assembler(idl_build_ixs);
    let disc_read = disc_read_tokens(ix_disc_len);
    let panic_support = panic_support_tokens();

    quote! {
        #[cfg(not(any(feature = "bytemuck", feature = "borsh", feature = "wincode")))]
        compile_error!(
            "Naclac Error: this program declares no account-data layout. Add a `bytemuck`, \
             `borsh` or `wincode` feature forwarded to `naclac-lang` (e.g. `bytemuck = \
             [\"naclac-lang/bytemuck\"]`), enabled by default."
        );

        #[cfg(feature = "solana")]
        const _: bool = naclac_lang::__NACLAC_LANG_HAS_SOLANA_RUNTIME;
        #[cfg(not(feature = "solana"))]
        const _: bool = naclac_lang::__NACLAC_LANG_HAS_PINOCCHIO_RUNTIME;
        #[cfg(feature = "bytemuck")]
        const _: bool = naclac_lang::__NACLAC_LANG_HAS_BYTEMUCK_LAYOUT;
        #[cfg(feature = "borsh")]
        const _: bool = naclac_lang::__NACLAC_LANG_HAS_BORSH_LAYOUT;
        #[cfg(feature = "wincode")]
        const _: bool = naclac_lang::__NACLAC_LANG_HAS_WINCODE_LAYOUT;

        #[doc(hidden)]
        pub const __NACLAC_EVENT_DISPATCH_TAG: &[u8] = &[#(#event_tag_bytes),*];
        #[doc(hidden)]
        pub const __NACLAC_EVENT_CPI_IN_USE: bool = #mod_name::__NACLAC_NEEDS_EVENT_CPI;

        #[cfg(all(not(feature = "no-entrypoint"), feature = "solana"))]
        naclac_lang::naclac_solana_entrypoint!(process_instruction);

        #panic_support

        // SIMD-0321: r1 = account input, r2 = ix_data[0] (`len` at -8, program id at +len).
        #[cfg(all(not(feature = "no-entrypoint"), not(feature = "solana")))]
        #[no_mangle]
        pub unsafe extern "C" fn entrypoint(input: *mut u8, ix_data_ptr: *const u8) -> u64 {
            let num_accounts = unsafe { *(input as *const u64) } as usize;
            let len = unsafe { *(ix_data_ptr.sub(8) as *const u64) } as usize;
            // SAFETY: the loader places `len` bytes at `ix_data_ptr`, then the 32-byte program id,
            // in the input buffer, which stays mapped until the program exits.
            let (instruction_data, program_id): (&'static [u8], &'static naclac_lang::prelude::Address) = unsafe {
                (
                    core::slice::from_raw_parts(ix_data_ptr, len),
                    &*(ix_data_ptr.add(len) as *const naclac_lang::prelude::Address),
                )
            };
            __naclac_dispatch_to_u64(program_id, input, num_accounts, instruction_data)
        }

        #[cfg(all(not(feature = "no-entrypoint"), not(feature = "solana")))]
        #[inline(always)]
        fn __naclac_dispatch_to_u64(
            program_id: &'static naclac_lang::prelude::Address,
            input: *mut u8,
            num_accounts: usize,
            instruction_data: &'static [u8],
        ) -> u64 {
            if instruction_data.len() < #ix_disc_len {
                return naclac_lang::prelude::program_result_to_u64(Err(
                    naclac_lang::prelude::NaclacError::InvalidInstructionData.err(0),
                ));
            }
            let instruction_discriminator = #disc_read;
            let mut __lookup_storage =
                [core::mem::MaybeUninit::<naclac_lang::pinocchio::AccountView>::uninit();
                    #mod_name::__NACLAC_LOOKUP_SLOTS];
            // SAFETY: `'static` stands for "until this frame returns". The dispatch below is the
            // last use of the storage and nothing else borrows it. The program exits after it, so
            // a reference a handler kept is never read.
            let __lookup: &'static mut [core::mem::MaybeUninit<naclac_lang::pinocchio::AccountView>;
                #mod_name::__NACLAC_LOOKUP_SLOTS] =
                unsafe { &mut *(&mut __lookup_storage as *mut _) };
            match instruction_discriminator {
                #(#direct_return_arms,)*
                _ => naclac_lang::prelude::program_result_to_u64(Err(
                    naclac_lang::prelude::NaclacError::InvalidInstructionData.err(0),
                )),
            }
        }

        #event_cpi_receive_fns
        // SAFETY: the loader maps the heap at this address, and a program may request up to
        // `MAX_HEAP_LENGTH` of it.
        #[cfg(all(
            not(feature = "no-entrypoint"),
            not(feature = "solana"),
            not(feature = "custom-heap"),
            any(target_os = "solana", target_arch = "bpf")
        ))]
        #[global_allocator]
        static __NACLAC_HEAP: naclac_lang::heap::FailFast<
            naclac_lang::pinocchio::entrypoint::BumpAllocator,
        > = naclac_lang::heap::FailFast::new(unsafe {
            naclac_lang::pinocchio::entrypoint::BumpAllocator::new_unchecked(
                naclac_lang::pinocchio::entrypoint::HEAP_START_ADDRESS as usize,
                naclac_lang::pinocchio::entrypoint::MAX_HEAP_LENGTH as usize,
            )
        });
        #[cfg(all(
            not(feature = "no-entrypoint"),
            not(feature = "solana"),
            not(any(target_os = "solana", target_arch = "bpf"))
        ))]
        mod __naclac_host_heap {
            extern crate std as __std;
        }

        #[cfg(feature = "solana")]
        pub fn process_instruction(
            program_id: &naclac_lang::solana_address::Address,
            accounts: &[naclac_lang::solana_account_info::AccountInfo<'_>],
            instruction_data: &[u8],
            duplicates: Option<&naclac_lang::prelude::DuplicateSlots>,
        ) -> naclac_lang::prelude::Result {
            // SAFETY: the references point into the loader's input buffer, which stays mapped until
            // the program exits. The handles made from them do not outlive the invocation.
            unsafe {
                let program_id: &'static naclac_lang::prelude::Address = core::mem::transmute(program_id);
                let accounts: &'static [naclac_lang::prelude::UncheckedAccountData] = core::mem::transmute(accounts);
                let instruction_data: &'static [u8] = core::mem::transmute(instruction_data);
                process_instruction_inner(
                    program_id,
                    naclac_lang::prelude::account_handles(accounts),
                    instruction_data,
                    duplicates,
                )
            }
        }

        // SIMD-0321 layout: [u64 len][ix_data][program_id: 32]; `ix_data_ptr` points to ix_data[0].
        #[cfg(not(feature = "solana"))]
        /// # Safety
        /// `input` and `ix_data_ptr` must be valid SIMD-0321 pointers supplied by the BPF loader.
        pub unsafe fn process_instruction(input: *mut u8, ix_data_ptr: *const u8) -> naclac_lang::prelude::ProgramResult {
            let num_accounts = unsafe { *(input as *const u64) } as usize;
            let len = unsafe { *(ix_data_ptr.sub(8) as *const u64) } as usize;
            let instruction_data: &'static [u8] =
                unsafe { core::slice::from_raw_parts(ix_data_ptr, len) };
            let program_id: &'static naclac_lang::prelude::Address =
                unsafe { &*(ix_data_ptr.add(len) as *const naclac_lang::prelude::Address) };
            process_instruction_inner(program_id, input, num_accounts, instruction_data)
        }

        #[cfg(not(feature = "solana"))]
        #[inline(always)]
        fn process_instruction_inner(
            program_id: &'static naclac_lang::prelude::Address,
            input: *mut u8,
            num_accounts: usize,
            instruction_data: &'static [u8],
        ) -> naclac_lang::prelude::ProgramResult {
            if instruction_data.len() < #ix_disc_len {
                return Err(naclac_lang::prelude::NaclacError::InvalidInstructionData.err(0));
            }
            let instruction_discriminator = #disc_read;
            let mut __lookup_storage =
                [core::mem::MaybeUninit::<naclac_lang::pinocchio::AccountView>::uninit();
                    #mod_name::__NACLAC_LOOKUP_SLOTS];
            // SAFETY: `'static` stands for "until this frame returns". The dispatch below is the
            // last use of the storage and nothing else borrows it. The program exits after it, so
            // a reference a handler kept is never read.
            let __lookup: &'static mut [core::mem::MaybeUninit<naclac_lang::pinocchio::AccountView>;
                #mod_name::__NACLAC_LOOKUP_SLOTS] =
                unsafe { &mut *(&mut __lookup_storage as *mut _) };
            match instruction_discriminator {
                #(#match_arms),*
                _ => Err(naclac_lang::prelude::NaclacError::InvalidInstructionData.err(0)),
            }
        }

        #[cfg(feature = "solana")]
        #[inline(always)]
        fn process_instruction_inner(
            program_id: &'static naclac_lang::prelude::Address,
            accounts: &'static [naclac_lang::prelude::UncheckedAccount],
            instruction_data: &'static [u8],
            __dups_opt: Option<&naclac_lang::prelude::DuplicateSlots>,
        ) -> naclac_lang::prelude::Result {
            if instruction_data.len() < #ix_disc_len {
                return Err(naclac_lang::prelude::NaclacError::InvalidInstructionData.err(0));
            }
            let instruction_discriminator = #disc_read;
            match instruction_discriminator {
                #(#match_arms),*
                _ => Err(naclac_lang::prelude::NaclacError::InvalidInstructionData.err(0)),
            }
        }

        #idl_assembler_tokens

        #mod_vis mod #mod_name {
            use super::*;
            #(#processed_content_items)*
        }

    }
}
