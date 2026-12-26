//! The `token::`, `mint::`, and `associated_token::` account constraints used by
//! `#[derive(Accounts)]`. Kept out of preludes so module names do not shadow user modules.

use {
    crate::{
        prelude::{
            Account, Address, InterfaceAccount, NaclacError, Signer, UncheckedAccount,
            TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID,
        },
        token::{Mint, TokenAccount},
    },
    alloc::boxed::Box,
};

#[cfg(feature = "bytemuck")]
use crate::{prelude::Loaded, wrappers::HoldsBorrow};

/// The field types `token::` and `associated_token::` (`D = TokenAccount`) and `mint::`
/// (`D = Mint`) can go on: `D`'s own account types, and types that claim no data type, which the
/// constraint checks at runtime. On any other type, such as a program's own account, its bytes
/// would be read as `D`.
#[diagnostic::on_unimplemented(
    message = "Naclac Error: `{Self}` can't take this constraint. Put `token::` on a token account (or `associated_token::`), `mint::` on a mint (`Account`/`InterfaceAccount`), or use `UncheckedAccount`."
)]
pub trait ConstraintTarget<D> {}

impl<D> ConstraintTarget<D> for UncheckedAccount {}
impl<D> ConstraintTarget<D> for Signer {}
impl ConstraintTarget<TokenAccount> for Account<TokenAccount> {}
impl ConstraintTarget<TokenAccount> for InterfaceAccount<TokenAccount> {}
impl ConstraintTarget<Mint> for Account<Mint> {}
impl ConstraintTarget<Mint> for InterfaceAccount<Mint> {}
impl<D, T: ConstraintTarget<D>> ConstraintTarget<D> for Box<T> {}
#[cfg(feature = "bytemuck")]
impl<D, T: HoldsBorrow + ConstraintTarget<D>> ConstraintTarget<D> for Loaded<T> {}

/// Binds `$info: UncheckedAccount` and `$data: &[u8]`; returns early on borrow failure.
macro_rules! account_data {
    ($account:expr => $info:ident, $data:ident) => {
        let $info = $crate::wrappers::ToUncheckedAccount::to_unchecked_account($account);
        let $data: &[u8] = match $crate::wrappers::NaclacAccount::held_data($account) {
            Some(held) => held,
            // SAFETY: the checks that use this macro only read the bytes.
            None => unsafe { $info.read_data() }
                .map_err(|_| $crate::prelude::NaclacError::AccountBorrowFailed)?,
        };
    };
}

/// Fails with `ConstraintOwner` unless `info` is owned by Token or Token-2022.
#[inline(always)]
fn require_token_program_owner(info: &UncheckedAccount) -> core::result::Result<(), NaclacError> {
    let owner = crate::prelude::Owner::program_owner(info);
    if owner != TOKEN_PROGRAM_ID && owner != TOKEN_2022_PROGRAM_ID {
        return Err(NaclacError::ConstraintOwner);
    }
    Ok(())
}

/// Fails with `ProgramIdMismatch` when `token_program` is given and does not own `info`.
/// Must run before data or generic Token-owner checks.
#[inline(always)]
fn require_owned_by(
    info: &UncheckedAccount,
    token_program: Option<&UncheckedAccount>,
) -> core::result::Result<(), NaclacError> {
    if let Some(token_program) = token_program {
        let expected = crate::wrappers::ToAddress::address(token_program);
        if crate::prelude::Owner::program_owner(info) != expected {
            return Err(NaclacError::ProgramIdMismatch);
        }
    }
    Ok(())
}

/// Returns `token_program`'s address if it is Token or Token-2022, else `ProgramIdMismatch`.
#[inline(always)]
fn token_program_address(
    token_program: Option<&UncheckedAccount>,
) -> core::result::Result<Address, NaclacError> {
    let Some(token_program) = token_program else {
        return Err(NaclacError::ProgramIdMismatch);
    };
    let address = crate::wrappers::ToAddress::address(token_program);
    if address != TOKEN_PROGRAM_ID && address != TOKEN_2022_PROGRAM_ID {
        return Err(NaclacError::ProgramIdMismatch);
    }
    Ok(address)
}

/// `token::mint` / `token::authority` / `token::token_program` constraint for token accounts.
pub mod token {
    use {
        super::{
            require_owned_by, require_token_program_owner, token_program_address, ConstraintTarget,
        },
        crate::{
            extensions::token_account_space,
            prelude::{
                Address, CpiHandle, CpiHandleMut, CpiSigner, NaclacError, UncheckedAccount,
                ValidateInterfaceLayout,
            },
            token::{initialize_account_with_owner_signed, TokenAccount},
            wrappers::{NaclacAccount, ToAddress, ToUncheckedAccount},
        },
        naclac_core::{
            constraint::{AccountConstraint, AccountConstraintInit, ConstraintRules},
            constraint_args,
        },
    };

    #[constraint_args]
    #[derive(Default)]
    pub struct Args {
        pub mint: Option<UncheckedAccount>,
        pub authority: Option<Address>,
        pub token_program: Option<UncheckedAccount>,
    }

    pub struct Constraint;

    pub const RULES: ConstraintRules = ConstraintRules { rules: &[] };

    impl<A> AccountConstraint<A> for Constraint
    where
        A: ToUncheckedAccount + NaclacAccount + ConstraintTarget<TokenAccount>,
    {
        type Args<'a> = Args;

        #[inline(always)]
        fn check(account: &A, args: &Args) -> core::result::Result<(), NaclacError> {
            account_data!(account => info, data);
            require_owned_by(&info, args.token_program.as_ref())?;
            if !A::OWNER_VALIDATED {
                require_token_program_owner(&info)?;
            }
            if let Some(mint) = &args.mint {
                TokenAccount::check_mint(data, &ToAddress::address(mint))?;
            }
            if let Some(authority) = &args.authority {
                TokenAccount::check_authority(data, authority)?;
            }
            // The typed wrappers `ConstraintTarget` allows validated the layout when they loaded.
            if !A::OWNER_VALIDATED {
                TokenAccount::validate_interface_layout(data)?;
            }
            Ok(())
        }
    }

    impl<A> AccountConstraintInit<A> for Constraint
    where
        A: ToUncheckedAccount + NaclacAccount + ConstraintTarget<TokenAccount>,
    {
        #[inline(always)]
        unsafe fn space(args: &Args) -> core::result::Result<usize, NaclacError> {
            let Some(mint) = &args.mint else {
                return Err(NaclacError::ConstraintAccountIsNone);
            };
            // SAFETY: the caller guarantees that nothing can write to the mint's data.
            token_account_space(unsafe { mint.read_held_data() })
        }

        #[inline(always)]
        fn owner(args: &Args) -> core::result::Result<Address, NaclacError> {
            token_program_address(args.token_program.as_ref())
        }

        #[inline(always)]
        fn initialize(
            account: &UncheckedAccount,
            index: usize,
            args: &Args,
            _signer_seeds: &[CpiSigner<'_, '_>],
        ) -> crate::prelude::Result<()> {
            let (Some(token_program), Some(mint), Some(authority)) =
                (args.token_program, args.mint, &args.authority)
            else {
                return Err(NaclacError::ConstraintAccountIsNone.err(index));
            };
            // `InitializeAccount3` takes no signer, so the account's seeds are not forwarded.
            initialize_account_with_owner_signed(
                CpiHandle::new(token_program),
                CpiHandleMut::new(*account),
                CpiHandle::new(mint),
                authority,
                &[],
            )
        }
    }
}

/// `mint::decimals` / `mint::authority` / `mint::freeze_authority` / `mint::token_program`.
pub mod mint {
    use {
        super::{
            require_owned_by, require_token_program_owner, token_program_address, ConstraintTarget,
        },
        crate::{
            prelude::{
                Address, CpiHandle, CpiHandleMut, CpiSigner, NaclacError, UncheckedAccount,
                ValidateInterfaceLayout,
            },
            token::{initialize_mint_signed, Mint},
            wrappers::{NaclacAccount, ToUncheckedAccount},
        },
        naclac_core::{
            constraint::{AccountConstraint, AccountConstraintInit, ConstraintRules},
            constraint_args,
        },
    };

    #[constraint_args]
    #[derive(Default)]
    pub struct Args {
        pub decimals: Option<u8>,
        pub authority: Option<Address>,
        pub freeze_authority: Option<Address>,
        pub token_program: Option<UncheckedAccount>,
    }

    pub struct Constraint;

    pub const RULES: ConstraintRules = ConstraintRules { rules: &[] };

    impl<A> AccountConstraint<A> for Constraint
    where
        A: ToUncheckedAccount + NaclacAccount + ConstraintTarget<Mint>,
    {
        type Args<'a> = Args;

        #[inline(always)]
        fn check(account: &A, args: &Args) -> core::result::Result<(), NaclacError> {
            account_data!(account => info, data);
            require_owned_by(&info, args.token_program.as_ref())?;
            if !A::OWNER_VALIDATED {
                require_token_program_owner(&info)?;
            }
            if let Some(decimals) = args.decimals {
                Mint::check_decimals(data, decimals)?;
            }
            if let Some(authority) = &args.authority {
                Mint::check_authority(data, authority)?;
            }
            if let Some(freeze_authority) = &args.freeze_authority {
                Mint::check_freeze_authority(data, freeze_authority)?;
            }
            // The typed wrappers `ConstraintTarget` allows validated the layout when they loaded.
            if !A::OWNER_VALIDATED {
                Mint::validate_interface_layout(data)?;
            }
            Ok(())
        }
    }

    impl<A> AccountConstraintInit<A> for Constraint
    where
        A: ToUncheckedAccount + NaclacAccount + ConstraintTarget<Mint>,
    {
        #[inline(always)]
        unsafe fn space(_args: &Args) -> core::result::Result<usize, NaclacError> {
            Ok(82)
        }

        #[inline(always)]
        fn owner(args: &Args) -> core::result::Result<Address, NaclacError> {
            token_program_address(args.token_program.as_ref())
        }

        #[inline(always)]
        fn initialize(
            account: &UncheckedAccount,
            index: usize,
            args: &Args,
            _signer_seeds: &[CpiSigner<'_, '_>],
        ) -> crate::prelude::Result<()> {
            let (Some(token_program), Some(decimals), Some(authority)) =
                (args.token_program, args.decimals, &args.authority)
            else {
                return Err(NaclacError::ConstraintAccountIsNone.err(index));
            };
            // `InitializeMint2` takes no signer, so the account's seeds are not forwarded.
            initialize_mint_signed(
                CpiHandle::new(token_program),
                CpiHandleMut::new(*account),
                decimals,
                authority,
                args.freeze_authority.as_ref(),
                &[],
            )
        }
    }
}

/// `associated_token::mint` / `authority` / `bump` / `token_program` / `associated_token_program`.
pub mod associated_token {
    use {
        super::{token_program_address, ConstraintTarget},
        crate::{
            associated_token::{
                check_associated_token_address, create, create_idempotent,
                create_idempotent_with_extra_accounts_signed, find_associated_token_bump,
                AtaCpiAccounts,
            },
            prelude::{
                Address, CpiHandle, CpiHandleMut, NaclacError, Owner, UncheckedAccount,
                ASSOCIATED_TOKEN_PROGRAM_ID,
            },
            token::TokenAccount,
            wrappers::{NaclacAccount, ToAddress, ToUncheckedAccount},
        },
        naclac_core::{
            constraint::{
                AccountConstraint, AccountConstraintCreate, ConstraintCreation, ConstraintRules,
            },
            constraint_args,
        },
    };

    #[constraint_args]
    #[derive(Default)]
    pub struct Args {
        pub mint: Option<UncheckedAccount>,
        pub authority: Option<UncheckedAccount>,
        pub bump: Option<u8>,
        pub token_program: Option<UncheckedAccount>,
        pub associated_token_program: Option<UncheckedAccount>,
    }

    pub struct Constraint;

    pub const RULES: ConstraintRules = ConstraintRules { rules: &[] };

    impl<A> AccountConstraint<A> for Constraint
    where
        A: ToUncheckedAccount + NaclacAccount + ConstraintTarget<TokenAccount>,
    {
        type Args<'a> = Args;

        #[inline(always)]
        fn check(account: &A, args: &Args) -> core::result::Result<(), NaclacError> {
            account_data!(account => info, data);
            let (Some(mint), Some(authority), Some(token_program)) =
                (&args.mint, &args.authority, &args.token_program)
            else {
                return Err(NaclacError::ConstraintAccountIsNone);
            };
            let mint = ToAddress::address(mint);
            let authority = ToAddress::address(authority);
            TokenAccount::check_mint(data, &mint)?;
            TokenAccount::check_authority(data, &authority)?;

            let token_program = ToAddress::address(token_program);
            if Owner::program_owner(&info) != token_program {
                return Err(NaclacError::ConstraintOwner);
            }

            #[cfg(feature = "pinocchio")]
            let actual: &Address = Address::from_address_ref(info.view.address());
            #[cfg(not(feature = "pinocchio"))]
            let actual_owned = ToAddress::address(&info);
            #[cfg(not(feature = "pinocchio"))]
            let actual: &Address = &actual_owned;
            if let Some(bump) = args.bump {
                return check_associated_token_address(
                    actual,
                    &authority,
                    &token_program,
                    &mint,
                    bump,
                );
            }
            if find_associated_token_bump(actual, &authority, &token_program, &mint).is_none() {
                return Err(NaclacError::ConstraintSeeds);
            }
            Ok(())
        }
    }

    impl<A> AccountConstraintCreate<A> for Constraint
    where
        A: ToUncheckedAccount + NaclacAccount + ConstraintTarget<TokenAccount>,
    {
        #[inline(always)]
        fn create(args: &Args, creation: ConstraintCreation<'_>) -> crate::prelude::Result<()> {
            let index = creation.index;
            let (Some(mint), Some(authority), Some(token_program), Some(program)) = (
                args.mint,
                args.authority,
                args.token_program,
                args.associated_token_program,
            ) else {
                return Err(NaclacError::ConstraintAccountIsNone.err(index));
            };
            token_program_address(Some(&token_program)).map_err(|e| e.err(index))?;
            if ToAddress::address(&program) != ASSOCIATED_TOKEN_PROGRAM_ID {
                return Err(NaclacError::ProgramIdMismatch.err(index));
            }

            let program = CpiHandle::new(program);
            let accounts = AtaCpiAccounts {
                payer: CpiHandleMut::new(creation.payer),
                associated_token: CpiHandleMut::new(creation.account),
                authority: CpiHandle::new(authority),
                mint: CpiHandle::new(mint),
                system_program: CpiHandle::new(creation.system_program),
                token_program: CpiHandle::new(token_program),
            };
            match creation.extra_accounts {
                Some(extra_accounts) => create_idempotent_with_extra_accounts_signed(
                    program,
                    accounts,
                    extra_accounts,
                    creation.payer_signer_seeds,
                ),
                None if creation.idempotent => create_idempotent(program, accounts),
                None => create(program, accounts),
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/constraints.rs"]
mod tests;
