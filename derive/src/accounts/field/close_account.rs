//! Account closure codegen for `#[account(close = destination)]`: transfers
//! lamports, resizes data to zero, and reassigns ownership to System Program.

use {
    crate::accounts::field::parser::{access_of, ParsedField},
    proc_macro2::TokenStream,
    quote::quote,
};

pub fn generate_close_logic(fields: &[ParsedField]) -> Vec<TokenStream> {
    let mut closes = Vec::new();

    for field in fields.iter().filter(|field| field.parse_error.is_none()) {
        if let Some(dest) = &field.close_destination {
            if !fields.iter().any(|f| f.ident == *dest) {
                let error_msg = format!(
                    "Naclac Error: `close = {}` on '{}' names no field of this struct.",
                    dest, field.ident
                );
                closes.push(quote! {
                    core::compile_error!(#error_msg);
                });
                continue;
            }

            let ty = &field.ty;
            let never_owned_msg = "Naclac Error: `close` on this field can never pass: its type \
                                   is owned by another program (`Program`, `Interface`, a token \
                                   account or mint). Remove `close`.";
            closes.push(quote! {
                const _: () = assert!(
                    !(<#ty as naclac_lang::prelude::NaclacAccount>::CHECKS_PROGRAM_ID
                        || (<#ty as naclac_lang::prelude::NaclacAccount>::OWNER_VALIDATED
                            && !<#ty as naclac_lang::prelude::NaclacAccount>::PROGRAM_OWNED)),
                    #never_owned_msg
                );
            });

            let target = field.access();
            let target_info =
                quote! { naclac_lang::prelude::ToUncheckedAccount::to_unchecked_account(__target) };

            let dest = access_of(dest, fields);
            let dest_info = quote! { naclac_lang::prelude::ToUncheckedAccount::to_unchecked_account(&self.#dest) };
            let idx = field.index;

            let close_body = quote! {
                if naclac_lang::prelude::ToAddress::address(__target) == naclac_lang::prelude::ToAddress::address(&self.#dest) {
                    return Err(naclac_lang::prelude::NaclacError::ConstraintClose.err(#idx));
                }

                #[cfg(feature = "solana")]
                {
                    let target_info = #target_info;
                    let dest_info = #dest_info;
                    if target_info.owner != program_id {
                        return Err(naclac_lang::prelude::NaclacError::ConstraintOwner.err(#idx));
                    }

                    let target_lamports = target_info.lamports()?;
                    dest_info.add_lamports(target_lamports)?;
                    target_info.sub_lamports(target_lamports)?;

                    naclac_lang::prelude::ToCpiHandleMut::to_cpi_handle_mut(__target).resize(0)?;
                    target_info.assign(&naclac_lang::prelude::SYSTEM_PROGRAM_ID);
                }

                #[cfg(not(feature = "solana"))]
                {
                    let target_info = #target_info;
                    let dest_info = #dest_info;
                    if target_info.owner() != *program_id {
                        return Err(naclac_lang::prelude::NaclacError::ConstraintOwner.err(#idx));
                    }

                    let target_lamports = target_info.lamports()?;
                    dest_info.add_lamports(target_lamports)?;
                    target_info.sub_lamports(target_lamports)?;

                    naclac_lang::prelude::ToCpiHandleMut::to_cpi_handle_mut(__target).resize(0)?;
                    let mut target_view = target_info.view;
                    unsafe {
                        target_view.assign(naclac_lang::prelude::SYSTEM_PROGRAM_ID.as_address());
                    }
                }
            };

            if field.is_optional {
                closes.push(quote! {
                    if let Some(__target) = self.#target.as_mut() {
                        #close_body
                    }
                });
            } else {
                closes.push(quote! {
                    let __target = &mut self.#target;
                    #close_body
                });
            }
        }
    }

    closes
}
