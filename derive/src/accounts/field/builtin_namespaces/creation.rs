//! Creating a mint or a token account with Token-2022 extensions: one batch sets up the
//! extensions, initializes the account and writes what comes after it. The batch lists only the
//! extensions written on the field.

use {
    super::{
        extensions::{
            self, Created, Extension, Value, WrittenKey, GROUP, GROUP_MEMBER, METADATA,
            MINT_EXTENSIONS,
        },
        written, Namespace,
    },
    crate::accounts::field::{
        checks::value_reference,
        init_cpi::{loaded_signer, program_marker_ident, Creation, OWN_SIGNER},
        parser::ParsedField,
    },
    proc_macro2::{Ident, TokenStream},
    quote::{format_ident, quote, ToTokens},
    syn::{Error, Expr},
};

/// How `field`'s account is created when a new one gets extensions, or `None` when it gets none.
/// `token_program` is the index of its token program.
pub(crate) fn with_extensions(
    namespace: &Namespace,
    field: &ParsedField,
    all_fields: &[ParsedField],
    token_program: usize,
) -> Option<Result<Creation, TokenStream>> {
    let mut extensions = extensions::written_extensions(&field.plugin_constraints, namespace);
    extensions.retain(|key| !matches!(key.extension.created, Created::Never));
    let first = extensions.first()?;
    let program = &all_fields[token_program];
    if program_marker_ident(&program.ty).as_deref() == Some("Token") {
        let error = Error::new_spanned(
            first.ident,
            format!(
                "Naclac Error: extensions need Token-2022, but `{}` is `Program<Token>`. Use \
                 `Program<Token2022>` or `Interface<TokenInterface>`.",
                program.ident
            ),
        );
        return Some(Err(error.to_compile_error()));
    }
    let account = NewAccount {
        field,
        all_fields,
        base: written(field, namespace),
        extensions,
        token_program,
    };
    let creation = if namespace.name == "mint" {
        account.mint()
    } else {
        Ok(account.token())
    };
    Some(creation.map_err(|error| error.to_compile_error()))
}

struct NewAccount<'a> {
    field: &'a ParsedField,
    all_fields: &'a [ParsedField],
    /// The namespace's own keys.
    base: Vec<(&'a Ident, &'a Expr)>,
    extensions: Vec<WrittenKey<'a>>,
    token_program: usize,
}

/// The accounts that sign for what is written after the mint, and the seeds of those that are
/// PDAs.
#[derive(Default)]
struct Signers {
    indexes: Vec<usize>,
    bindings: TokenStream,
    signers: Vec<TokenStream>,
}

/// What is written after the mint.
#[derive(Default)]
struct After {
    bindings: TokenStream,
    /// Statements that need the mint's handle.
    handles: TokenStream,
    steps: Vec<TokenStream>,
    /// Statements that follow the batch.
    rest: TokenStream,
    /// The lengths added to the mint.
    lengths: Vec<TokenStream>,
}

fn entry_len(entry: &str) -> TokenStream {
    let path = extensions::path();
    let entry = format_ident!("{}", entry);
    quote! { #path::entry_len::<naclac_lang::prelude::#entry>() }
}

/// The value of a step's field.
fn step_value(key: &WrittenKey) -> TokenStream {
    let local = key.local();
    match key.key.value {
        Value::OptAddress => quote! { #local.as_ref() },
        Value::Address => quote! { &#local },
        Value::AccountState => quote! { #local as u8 },
        _ => quote! { #local },
    }
}

fn step_type(value: Value) -> TokenStream {
    match value {
        Value::OptAddress => quote! { ::core::option::Option<naclac_lang::prelude::Address> },
        Value::Address => quote! { naclac_lang::prelude::Address },
        Value::AccountState => quote! { naclac_lang::prelude::AccountState },
        Value::Number(ty) => format_ident!("{}", ty).to_token_stream(),
        Value::Text => quote! { &str },
        Value::Flag | Value::Account | Value::OptAccount | Value::ExtensionTypes => quote! {},
    }
}

/// The step that points `pointer` to the mint itself, with no authority.
fn pointer_to_itself(pointer: &Extension, step: &str) -> TokenStream {
    let step = format_ident!("{}", step);
    let fields = pointer.keys.iter().enumerate().map(|(index, key)| {
        let name = format_ident!("{}", key.step_field);
        if index == 0 {
            quote! { #name: ::core::option::Option::Some(&__mint_address) }
        } else {
            quote! { #name: ::core::option::Option::None }
        }
    });
    quote! { naclac_lang::prelude::#step { mint: &__mint, #(#fields),* } }
}

impl<'a> NewAccount<'a> {
    fn keys_of(&self, name: &str) -> Vec<&WrittenKey<'a>> {
        self.extensions
            .iter()
            .filter(|key| key.extension.name == name)
            .collect()
    }

    fn key(&self, extension: &str, name: &str) -> &WrittenKey<'a> {
        self.extensions
            .iter()
            .find(|key| key.extension.name == extension && key.key.name == name)
            .expect("the field parser requires every key of a new extension")
    }

    /// The value of one of the namespace's own keys.
    fn base_value(&self, name: &str) -> Option<&'a Expr> {
        let written = self.base.iter().find(|(key, _)| *key == name);
        written.map(|&(_, value)| value)
    }

    /// The index of the field `value` names.
    fn field_index(&self, value: &Expr) -> Option<usize> {
        let Expr::Path(path) = value else {
            return None;
        };
        let ident = path.path.get_ident()?;
        self.all_fields.iter().position(|f| &f.ident == ident)
    }

    fn reference(&self, value: &Expr) -> TokenStream {
        value_reference(value, self.all_fields)
    }

    /// `let __<name>: <ty> = <value>;` for one of the namespace's own keys.
    fn base_binding(&self, name: &str, ty: TokenStream) -> TokenStream {
        let Some(value) = self.base_value(name) else {
            return quote! {};
        };
        let source = self.reference(value);
        let local = format_ident!("__{}", name);
        quote! { let #local: #ty = naclac_lang::prelude::ConstraintValue::into_value(#source); }
    }

    fn program_binding(&self) -> TokenStream {
        let index = self.token_program;
        quote! {
            let __token_program =
                naclac_lang::prelude::ToUncheckedAccount::to_unchecked_account(&accounts[#index]);
        }
    }

    fn owner(&self) -> TokenStream {
        let path = extensions::path();
        quote! { #path::token_2022_address(&__token_program) }
    }

    /// `let <local> = <handle>;`, a handle that only reads the account of the field `index`.
    fn handle(&self, local: &str, index: usize) -> TokenStream {
        let local = format_ident!("{}", local);
        quote! {
            // SAFETY: the fields are still being loaded, so nothing refers to their data.
            let #local = unsafe {
                naclac_lang::prelude::CpiHandle::new_lent(
                    naclac_lang::prelude::ToUncheckedAccount::to_unchecked_account(
                        &accounts[#index],
                    ),
                )
            };
        }
    }

    /// The index of the field `value` names, adding its seeds to `signers` when it is a PDA.
    fn signer(
        &self,
        name: &str,
        extension: &str,
        value: &Expr,
        signers: &mut Signers,
    ) -> syn::Result<usize> {
        let named = self.field_index(value).filter(|&index| {
            let field = &self.all_fields[index];
            let is_own_pda = field.pda_seed.is_some() && field.pda_program.is_none();
            !field.is_optional && (is_signer(field) || is_own_pda)
        });
        let Some(index) = named else {
            return Err(Error::new_spanned(
                value,
                format!(
                    "Naclac Error: `{name}` signs when `{extension}` is written, so it must name a \
                     `Signer` field, or a field with `seeds` of this program."
                ),
            ));
        };
        let field = &self.all_fields[index];
        if is_signer(field) || signers.indexes.contains(&index) {
            return Ok(index);
        }
        signers.indexes.push(index);
        if index == self.field.index {
            let own = format_ident!("{}", OWN_SIGNER);
            signers.signers.push(quote! { #own.signer() });
        } else if let Some((bindings, signer)) = loaded_signer(field) {
            signers.bindings.extend(bindings);
            signers.signers.push(signer);
        }
        Ok(index)
    }

    fn mint(&self) -> syn::Result<Creation> {
        let path = extensions::path();
        let mut bindings = self.program_binding();
        bindings.extend(self.base_binding("decimals", quote! { u8 }));
        let address = quote! { naclac_lang::prelude::Address };
        bindings.extend(self.base_binding("authority", address.clone()));
        bindings.extend(self.base_binding("freeze_authority", address));
        let freeze_authority = match self.base_value("freeze_authority") {
            Some(_) => quote! { ::core::option::Option::Some(&__freeze_authority) },
            None => quote! { ::core::option::Option::None },
        };

        let mut steps = Vec::new();
        let mut lengths = Vec::new();
        let mut points_to_itself = false;
        for extension in MINT_EXTENSIONS {
            let Created::Before { step, entry } = &extension.created else {
                continue;
            };
            let keys = self.keys_of(extension.name);
            if keys.is_empty() {
                let is_needed = self.extensions.iter().any(|key| {
                    matches!(&key.extension.created, Created::After { pointer, .. }
                        if *pointer == extension.name)
                });
                if is_needed {
                    points_to_itself = true;
                    steps.push(pointer_to_itself(extension, step));
                    lengths.push(entry_len(entry));
                }
                continue;
            }
            let mut fields = Vec::new();
            for key in keys.iter().filter(|key| key.key.value != Value::Flag) {
                let source = self.reference(key.value);
                bindings.extend(key.binding(step_type(key.key.value), source));
                let name = format_ident!("{}", key.key.step_field);
                let value = step_value(key);
                fields.push(quote! { #name: #value });
            }
            let step = format_ident!("{}", step);
            steps.push(quote! { naclac_lang::prelude::#step { mint: &__mint, #(#fields),* } });
            lengths.push(entry_len(entry));
        }
        if points_to_itself {
            bindings.extend(quote! {
                let __mint_address = naclac_lang::prelude::ToAddress::address(info);
            });
        }

        let mut signers = Signers::default();
        let after = self.after_mint(&mut signers)?;
        bindings.extend(after.bindings);
        let space = quote! { const { #path::extended_len(#(#lengths)+*) } };
        let rent_space = (!after.steps.is_empty()).then(|| {
            let added = after.lengths;
            quote! { #path::extended_len(const { #(#lengths)+* } #(+ #added)*) }
        });

        let Signers {
            bindings: seeds,
            signers,
            ..
        } = signers;
        let After {
            handles,
            steps: after_steps,
            rest,
            ..
        } = after;
        let initialize = quote! {
            #seeds
            let __signers: &[naclac_lang::prelude::CpiSigner] = &[#(#signers),*];
            let __mint = naclac_lang::prelude::CpiHandleMut::new(*info);
            #handles
            #path::initialize(
                __token_program,
                (
                    (#(#steps,)*),
                    naclac_lang::prelude::InitializeMintStep {
                        mint: &__mint,
                        decimals: __decimals,
                        mint_authority: &__authority,
                        freeze_authority: #freeze_authority,
                    },
                    #(#after_steps,)*
                ),
                __signers,
            )?;
            #rest
        };
        Ok(Creation {
            bindings,
            owner: self.owner(),
            space,
            rent_space,
            initialize,
        })
    }

    /// The metadata, the group and the group membership of a new mint.
    fn after_mint(&self, signers: &mut Signers) -> syn::Result<After> {
        let mut after = After::default();
        let written = self
            .extensions
            .iter()
            .find(|key| matches!(key.extension.created, Created::After { .. }));
        let (Some(first), Some(authority)) = (written, self.base_value("authority")) else {
            return Ok(after);
        };
        let index = self.signer("authority", first.extension.name, authority, signers)?;
        after.handles = self.handle("__mint_authority", index);
        for extension in MINT_EXTENSIONS {
            let Created::After { entry, .. } = &extension.created else {
                continue;
            };
            if self.keys_of(extension.name).is_empty() {
                continue;
            }
            after.lengths.extend(entry.map(entry_len));
            match extension.name {
                METADATA => self.metadata(&mut after)?,
                GROUP => self.group(&mut after),
                GROUP_MEMBER => self.group_member(&mut after, signers)?,
                other => unreachable!("`{other}` has no step after the mint"),
            }
        }
        Ok(after)
    }

    fn metadata(&self, after: &mut After) -> syn::Result<()> {
        let path = extensions::path();
        let [name, symbol, uri] = ["name", "symbol", "uri"].map(|text| {
            let source = self.reference(self.key(METADATA, text).value);
            quote! { naclac_lang::prelude::ConstraintValue::into_value(#source) }
        });
        after.bindings.extend(quote! {
            let __text = naclac_lang::prelude::TokenMetadataInitializeParams {
                name: #name,
                symbol: #symbol,
                uri: #uri,
            };
        });
        after
            .lengths
            .push(quote! { #path::metadata_entry_len(&__text) });

        let key = self.key(METADATA, "update_authority");
        let (update_authority, clear, kept) = if key.is_none() {
            let clear = quote! {
                naclac_lang::prelude::UpdateTokenMetadataAuthorityStep {
                    metadata: &__mint,
                    current_authority: &__mint_authority,
                    new_authority: ::core::option::Option::None,
                },
            };
            let none = quote! { ::core::option::Option::None };
            (quote! { __mint_authority }, clear, none)
        } else {
            let Some(index) = self.field_index(key.value) else {
                return Err(Error::new_spanned(
                    key.value,
                    "Naclac Error: `update_authority` of `metadata` must name a field of this \
                     struct, or be `None`: Token-2022 reads it from an account.",
                ));
            };
            after
                .handles
                .extend(self.handle("__update_authority", index));
            let kept = quote! { ::core::option::Option::Some(__update_authority) };
            (quote! { __update_authority }, quote! {}, kept)
        };
        after.handles.extend(quote! {
            let __text_fits = #path::metadata_fits_batch(&__text);
        });
        after.steps.push(quote! {
            naclac_lang::prelude::BatchSteps::when(
                (
                    naclac_lang::prelude::InitializeTokenMetadataStep {
                        metadata: &__mint,
                        update_authority: &#update_authority,
                        mint: &__mint,
                        mint_authority: &__mint_authority,
                        name: __text.name,
                        symbol: __text.symbol,
                        uri: __text.uri,
                    },
                    #clear
                ),
                __text_fits,
            )
        });
        after.rest.extend(quote! {
            if !__text_fits {
                #path::initialize_metadata(
                    __token_program,
                    *info,
                    __mint_authority,
                    #kept,
                    __text,
                    __signers,
                )?;
            }
        });
        Ok(())
    }

    fn group(&self, after: &mut After) {
        for key in self.keys_of(GROUP) {
            let source = self.reference(key.value);
            after
                .bindings
                .extend(key.binding(step_type(key.key.value), source));
        }
        let update_authority = step_value(self.key(GROUP, "update_authority"));
        let max_size = step_value(self.key(GROUP, "max_size"));
        after.steps.push(quote! {
            naclac_lang::prelude::InitializeTokenGroupStep {
                group: &__mint,
                mint: &__mint,
                mint_authority: &__mint_authority,
                update_authority: #update_authority,
                max_size: #max_size,
            }
        });
    }

    fn group_member(&self, after: &mut After, signers: &mut Signers) -> syn::Result<()> {
        let group = self.key(GROUP_MEMBER, "group");
        let named = self.field_index(group.value).filter(|&index| {
            let field = &self.all_fields[index];
            field.is_mut && !field.is_optional && index != self.field.index
        });
        let Some(index) = named else {
            return Err(Error::new_spanned(
                group.value,
                "Naclac Error: `group` of `group_member` must name another field that is `mut`, \
                 because Token-2022 counts the new member in it.",
            ));
        };
        let group = &self.all_fields[index].ident;
        let name = "group_update_authority";
        let authority = self.key(GROUP_MEMBER, name).value;
        let authority = self.signer(name, GROUP_MEMBER, authority, signers)?;
        after
            .handles
            .extend(self.handle("__group_update_authority", authority));
        after.handles.extend(quote! {
            let __group = naclac_lang::prelude::ToCpiHandleMut::to_cpi_handle_mut(&mut #group);
        });
        after.steps.push(quote! {
            naclac_lang::prelude::InitializeTokenGroupMemberStep {
                member: &__mint,
                member_mint: &__mint,
                member_mint_authority: &__mint_authority,
                group: &__group,
                group_update_authority: &__group_update_authority,
            }
        });
        Ok(())
    }

    /// A token account whose owner can't change, the one extension a new token account is given
    /// by hand.
    fn token(&self) -> Creation {
        let path = extensions::path();
        let index = self.field.index;
        let mut bindings = self.program_binding();
        let account = quote! { naclac_lang::prelude::UncheckedAccount };
        bindings.extend(self.base_binding("mint", account));
        let address = quote! { naclac_lang::prelude::Address };
        bindings.extend(self.base_binding("authority", address));
        Creation {
            bindings,
            owner: self.owner(),
            // SAFETY: the fields are still being loaded, so nothing refers to their data.
            space: quote! {
                unsafe { #path::immutable_owner_space(&__mint) }.map_err(|e| e.err(#index))?
            },
            rent_space: None,
            initialize: quote! {
                let __account = naclac_lang::prelude::CpiHandleMut::new(*info);
                let __mint = naclac_lang::prelude::CpiHandle::new(__mint);
                #path::initialize(
                    __token_program,
                    (
                        naclac_lang::prelude::InitializeImmutableOwnerStep { account: &__account },
                        naclac_lang::prelude::InitializeAccountStep {
                            account: &__account,
                            mint: &__mint,
                            owner: &__authority,
                        },
                    ),
                    &[],
                )?;
            },
        }
    }
}

fn is_signer(field: &ParsedField) -> bool {
    field.is_signer || crate::type_classify::is_exactly(&field.ty, "Signer")
}

#[cfg(test)]
#[path = "../../../../tests/unit/accounts/field/builtin_namespaces/creation.rs"]
mod tests;
