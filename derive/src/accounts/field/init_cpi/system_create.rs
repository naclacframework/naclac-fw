//! Creating an account with the system program when no constraint namespace
//! creates it: space and rent, the `create_account` CPI for the solana or
//! pinocchio runtime, and writing the discriminator.

use {super::InitCtx, proc_macro2::TokenStream, quote::quote, syn::Type};

fn extract_inner_type(ty: &Type) -> TokenStream {
    let is_box =
        matches!(ty, Type::Path(p) if p.path.segments.last().is_some_and(|s| s.ident == "Box"));
    let unboxed = if is_box {
        crate::type_classify::first_generic_type(ty).unwrap_or(ty)
    } else {
        ty
    };
    if crate::type_classify::is_account_wrapper(unboxed) {
        if let Some(inner) = crate::type_classify::first_generic_type(unboxed) {
            return quote! { #inner };
        }
    }
    quote! { #ty }
}

pub(super) fn tokens(ctx: &InitCtx) -> TokenStream {
    let field = ctx.field;
    let init_config = ctx.init_config;
    let payer_ref = &ctx.payer_ref;
    let signer_seeds_logic = &ctx.signer_seeds_logic;
    let create_signer_seeds_logic = &ctx.create_signer_seeds_logic;
    let system_program_idx = ctx.system_program_idx;

    let inner_type = extract_inner_type(&field.ty);
    let space_tokens = if let Some(space) = &init_config.space {
        quote! { (#space) }
    } else {
        // `SPACE` gives the real serialized size; `size_of` under-allocates heap fields.
        quote! { (#inner_type::SPACE) }
    };

    let idx = field.index;
    let check_init_tokens = if field.is_init_if_needed {
        quote! {}
    } else {
        quote! {
            if !__needs_init {
                return Err(naclac_lang::prelude::NaclacError::AccountAlreadyInitialized.err(#idx));
            }
        }
    };
    // A matching discriminator alone does not prove ownership by this program.
    let ty = &field.ty;
    let owner_check = quote! {
        if <#ty as naclac_lang::prelude::NaclacAccount>::PROGRAM_OWNED {
            let __owner = naclac_lang::prelude::Owner::program_owner(info);
            if __owner != naclac_lang::prelude::ToAddress::address(program_id) {
                return Err(naclac_lang::prelude::NaclacError::ConstraintOwner.err(#idx));
            }
        }
    };
    let mark_created = super::mark_created(field);
    let existing_owner_check = if field.is_init_if_needed {
        quote! { else { #owner_check } }
    } else {
        quote! {}
    };
    let create_call_solana = if field.is_init_unchecked {
        quote! { naclac_lang::prelude::system_program::create_account_signed_unchecked }
    } else {
        quote! { naclac_lang::prelude::system_program::create_account_signed }
    };
    let create_call_pinocchio = if field.is_init_unchecked {
        quote! { naclac_lang::prelude::system_program::create_account_unchecked_for_init }
    } else {
        quote! { naclac_lang::prelude::system_program::create_account_checked_for_init }
    };

    quote! {
        let __disc_len: usize =
            <#inner_type as naclac_lang::prelude::Discriminator>::DISCRIMINATOR.len();
        let __needs_init = if info.data_is_empty()? {
            true
        } else {
            #[cfg(feature = "solana")]
            {
                let __data = info.try_borrow_data()?;
                if __disc_len == 8 {
                    __data.len() >= 8 && __data[0..8] == [0u8; 8]
                } else {
                    __disc_len > 0
                        && __data.len() >= __disc_len
                        && __data[..__disc_len].iter().all(|__b| *__b == 0)
                }
            }
            #[cfg(not(feature = "solana"))]
            {
                // All-zero discriminator bytes mark an uninitialized account
                // (all-zero discriminators are rejected at compile time).
                let __data_ptr = info.view.data_ptr();
                let __data_len = info.view.data_len();
                if __disc_len == 8 {
                    __data_len >= 8 && unsafe { *(__data_ptr as *const u64) } == 0
                } else {
                    __disc_len > 0
                        && __data_len >= __disc_len
                        && (0..__disc_len).all(|__i| unsafe { *__data_ptr.add(__i) } == 0)
                }
            }
        };

        #check_init_tokens

        if __needs_init {
            #mark_created
            #[cfg(feature = "solana")]
            {
                let lamports = __naclac_rent.minimum_balance((#space_tokens) as usize)?;

                #signer_seeds_logic
                #create_signer_seeds_logic

                let __sys_info = &accounts[#system_program_idx];
                if (__sys_info).address() != naclac_lang::prelude::SYSTEM_PROGRAM_ID {
                    return Err(naclac_lang::prelude::NaclacError::ProgramIdMismatch.err(#system_program_idx));
                }

                let __payer_info_wrapper = naclac_lang::prelude::ToUncheckedAccount::to_unchecked_account(#payer_ref);

                if info.data_is_empty()? {
                    #create_call_solana(
                        naclac_lang::prelude::CpiHandleMut { info: __payer_info_wrapper, _phantom: core::marker::PhantomData },
                        naclac_lang::prelude::CpiHandleMut { info: info.clone(), _phantom: core::marker::PhantomData },
                        naclac_lang::prelude::CpiHandle { info: __sys_info.clone(), _phantom: core::marker::PhantomData },
                        lamports,
                        (#space_tokens) as u64,
                        program_id,
                        create_signer_seeds,
                    )?;
                } else {
                    #owner_check
                }

                let mut __account_data = info.try_borrow_mut_data()?;
                __account_data
                    .get_mut(..__disc_len)
                    .ok_or_else(|| naclac_lang::prelude::NaclacError::AccountDataTooSmall.err(#idx))?
                    .copy_from_slice(<#inner_type as naclac_lang::prelude::Discriminator>::DISCRIMINATOR);
            }

            #[cfg(not(feature = "solana"))]
            {
                #signer_seeds_logic
                #create_signer_seeds_logic

                let __sys_info = &accounts[#system_program_idx];
                if __sys_info.address() != naclac_lang::prelude::SYSTEM_PROGRAM_ID {
                    return Err(naclac_lang::prelude::NaclacError::ProgramIdMismatch.err(#system_program_idx));
                }

                let __payer_info = #payer_ref;

                if info.data_is_empty()? {
                    let __space = (#space_tokens) as usize;
                    let __lamports = __naclac_rent.minimum_balance(__space)?;
                    #create_call_pinocchio(
                        &__payer_info.view,
                        &info.view,
                        __lamports,
                        __space as u64,
                        program_id,
                        create_signer_seeds,
                    )?;
                } else {
                    #owner_check
                }

                if info.view.data_len() < __disc_len {
                    return Err(naclac_lang::prelude::NaclacError::AccountDataTooSmall.err(#idx));
                }
                // SAFETY: the account's data is at least `__disc_len` bytes long.
                unsafe {
                    let ptr = info.view.data_ptr() as *mut u8;
                    let slice = core::slice::from_raw_parts_mut(ptr, __disc_len);
                    slice.copy_from_slice(<#inner_type as naclac_lang::prelude::Discriminator>::DISCRIMINATOR);
                }
            }
        } #existing_owner_check
    }
}
