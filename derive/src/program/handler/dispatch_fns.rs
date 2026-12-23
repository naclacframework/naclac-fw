//! Per-instruction `__dispatch_<handler>` functions for pinocchio and solana:
//! decode args, load/validate accounts, call the handler, set return data, and
//! run `teardown` on `Ok`.

use {
    super::{args::ArgsCode, signature::HandlerSignature, ProgramCtx},
    crate::program::return_data::set_return_data_tokens,
    quote::{format_ident, quote},
    syn::{Item, ItemFn, Type},
};

pub(super) fn dispatch_items(
    ctx: &ProgramCtx,
    func: &ItemFn,
    sig: &HandlerSignature,
    args: &ArgsCode,
    return_ty: &Option<Type>,
) -> Vec<Item> {
    let func_name = &func.sig.ident;
    let mod_name = ctx.mod_name;
    let ix_disc_len = ctx.ix_disc_len;
    let ctx_struct = &sig.ctx_struct;
    let args_deserialization = &args.deserialization;
    let slice_arg_names = &args.slice_arg_names;
    let slice_start = &args.slice_start;
    let arg_names = &sig.arg_names;
    let mut items: Vec<Item> = Vec::new();

    let arg_injections = arg_names.iter().map(|name| {
        if slice_arg_names.contains(name) {
            quote! { , &instruction_data[#slice_start..] }
        } else {
            quote! { , #name }
        }
    });
    let arg_injections = quote! { #(#arg_injections)* };

    let dispatch_func_name = format_ident!("__dispatch_{}", func_name);

    let set_return_data_pinocchio = set_return_data_tokens(
        return_ty,
        quote! { naclac_lang::prelude::pinocchio::cpi::set_return_data },
    );
    let set_return_data_solana =
        set_return_data_tokens(return_ty, quote! { naclac_lang::cpi::sdk::set_return_data });

    items.push(syn::parse_quote! {
        #[cfg(not(feature = "solana"))]
        pub(crate) fn #dispatch_func_name<const __NACLAC_LOOKUP: usize>(
            program_id: &'static naclac_lang::prelude::Address,
            __input: *mut u8,
            __num_accounts: usize,
            __lookup: &'static mut [core::mem::MaybeUninit<naclac_lang::pinocchio::AccountView>;
                __NACLAC_LOOKUP],
            instruction_data: &'static [u8],
        ) -> naclac_lang::prelude::ProgramResult {
            const {
                assert!(
                    __NACLAC_LOOKUP >= <#ctx_struct>::LOOKUP_SLOTS,
                    "Naclac Error: the program's account lookup array is smaller than this instruction's accounts struct needs."
                )
            };
            #args_deserialization
            // SAFETY: runtime entrypoint pointers and `__lookup` length asserted above.
            let (accounts, bumps) = unsafe {
                #ctx_struct::load_and_validate::<#ix_disc_len>(
                    program_id,
                    __input,
                    __num_accounts,
                    __lookup.as_mut_ptr(),
                    instruction_data,
                )
            }?;
            // The program exits after the dispatch, so the accounts' borrows are never released.
            let mut accounts = ::core::mem::ManuallyDrop::new(accounts);
            let ctx = naclac_lang::prelude::Context::new(program_id, &mut *accounts, bumps);
            let __result = #mod_name::#func_name(ctx #arg_injections);
            #set_return_data_pinocchio
            if __result.is_ok() {
                accounts.teardown(program_id, &bumps)?;
            }
            __result.map(|_| ())
        }
    });

    items.push(syn::parse_quote! {
        #[cfg(feature = "solana")]
        pub(crate) fn #dispatch_func_name(
            program_id: &naclac_lang::prelude::Address,
            accounts: &[naclac_lang::prelude::UncheckedAccount],
            instruction_data: &[u8],
            __duplicates: Option<&naclac_lang::prelude::DuplicateSlots>,
        ) -> naclac_lang::prelude::Result {
            #args_deserialization
            let (accounts, bumps) = #ctx_struct::load_and_validate::<#ix_disc_len>(
                program_id,
                accounts,
                instruction_data,
                __duplicates,
            )?;
            let mut accounts = ::core::mem::ManuallyDrop::new(accounts);
            let ctx = naclac_lang::prelude::Context::new(
                program_id,
                #ctx_struct::as_mut_payload(&mut *accounts),
                bumps,
            );
            let __result = #mod_name::#func_name(ctx #arg_injections);
            #set_return_data_solana
            if __result.is_ok() {
                #ctx_struct::teardown_payload(&mut *accounts, program_id, &bumps)?;
            }
            __result.map(|_| ())
        }
    });

    items
}
