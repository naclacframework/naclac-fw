//! The `token::` constraint: checks and `init` for a token account.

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
        token::{initialize_account_with_owner, TokenAccount},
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
    /// `Some(None)` is an account without a delegate.
    pub delegate: Option<Option<Address>>,
    /// `Some(None)` is an account without a close authority.
    pub close_authority: Option<Option<Address>>,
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
        if let Some(delegate) = &args.delegate {
            TokenAccount::check_delegate(data, delegate.as_ref())?;
        }
        if let Some(close_authority) = &args.close_authority {
            TokenAccount::check_close_authority(data, close_authority.as_ref())?;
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
        initialize_account_with_owner(
            CpiHandle::new(token_program),
            CpiHandleMut::new(*account),
            CpiHandle::new(mint),
            authority,
        )
    }
}
